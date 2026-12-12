use crate::{
    err,
    formats::{is_pdf, Converted, Kind},
    owned, Store,
};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::{Manager, State, WebviewWindow};

const PROFILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry">
  <item oor:path="/org.openoffice.Office.Common/Security/Scripting">
    <prop oor:name="DisableMacrosExecution" oor:op="fuse"><value>true</value></prop>
    <prop oor:name="DisableActiveContent" oor:op="fuse"><value>true</value></prop>
    <prop oor:name="BlockUntrustedRefererLinks" oor:op="fuse"><value>true</value></prop>
    <prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop>
  </item>
  <item oor:path="/org.openoffice.Office.Calc/Content/Update">
    <prop oor:name="Link" oor:op="fuse"><value>1</value></prop>
  </item>
  <item oor:path="/org.openoffice.Office.Writer/Content/Update">
    <prop oor:name="Link" oor:op="fuse"><value>2</value></prop>
  </item>
</oor:items>"#;

fn executable(path: &Path) -> Option<PathBuf> {
    let path = fs::canonicalize(path).ok()?;
    if !path.is_file()
        || !path.file_name()?.eq_ignore_ascii_case("soffice.com")
            && !path.file_name()?.eq_ignore_ascii_case("soffice.exe")
    {
        return None;
    }
    let program = path.parent()?;
    if !program.join("soffice.bin").is_file() {
        return None;
    }
    let cli = program.join("soffice.com");
    cli.is_file().then_some(cli)
}

pub(crate) fn bundled(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .resource_dir()
        .ok()
        .and_then(|dir| executable(&dir.join("office-runtime/program/soffice.com")))
}

fn locate(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if let Some(exe) = bundled(app) {
        return Ok(exe);
    }
    let selected = crate::data_dir(app)
        .ok()
        .and_then(|dir| fs::read_to_string(dir.join("libreoffice-path")).ok());
    selected.map(PathBuf::from).into_iter()
        .chain(["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os)
            .map(|base| PathBuf::from(base).join("LibreOffice/program/soffice.com")))
        .find_map(|path| executable(&path))
        .ok_or_else(|| "Limbo’s Office converter is missing. Install Limbo Full, or locate an existing LibreOffice installation.".into())
}

#[tauri::command]
pub(crate) fn set_libreoffice(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let exe = executable(Path::new(&path))
        .ok_or("Choose soffice.exe or soffice.com in LibreOffice’s program folder.")?;
    crate::atomic_write(
        &crate::data_dir(&app)?.join("libreoffice-path"),
        exe.to_string_lossy().as_bytes(),
    )
}

fn validate_package(file: File, required: &str) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|_| "This Office file is damaged or password-protected.")?;
    if zip.len() > 25_000 {
        return Err("This Office archive contains too many entries.".into());
    }
    zip.by_name(required)
        .map_err(|_| "This Office file does not match its extension.")?;
    let mut total = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|_| "This Office archive is damaged or encrypted.")?;
        total = total.saturating_add(entry.size());
        if total > 512 * 1024 * 1024 || entry.enclosed_name().is_none() {
            return Err("This Office archive is too large or has invalid paths.".into());
        }
        let name = entry.name().to_ascii_lowercase();
        if name.contains("/embeddings/")
            || name.contains("vbaproject")
            || name.starts_with("xl/externallinks/")
            || name == "xl/connections.xml"
        {
            return Err("This Office file contains embedded objects, macros, or external data. Export it to PDF to open it in Limbo.".into());
        }
        if name.ends_with(".rels") {
            if entry.size() > 2 * 1024 * 1024 {
                return Err("Office relationships are too large to validate.".into());
            }
            let mut xml = String::new();
            (&mut entry)
                .take(2 * 1024 * 1024 + 1)
                .read_to_string(&mut xml)
                .map_err(err)?;
            if xml.len() > 2 * 1024 * 1024 {
                return Err("Office relationships are too large to validate.".into());
            }
            let doc =
                roxmltree::Document::parse(&xml).map_err(|_| "Invalid Office relationships.")?;
            if doc.descendants().any(|node| {
                node.attribute("TargetMode")
                    .is_some_and(|mode| mode.eq_ignore_ascii_case("External"))
                    && !(node
                        .attribute("Type")
                        .is_some_and(|kind| kind.ends_with("/hyperlink"))
                        && node.attribute("Target").is_some_and(|url| {
                            url.starts_with("https://")
                                || url.starts_with("http://")
                                || url.starts_with("mailto:")
                        }))
            }) {
                return Err("This Office file links to external resources. Export it to PDF to preview it safely.".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn package(required: &str, kind: &str) -> File {
        let mut zip = zip::ZipWriter::new(tempfile::tempfile().unwrap());
        zip.start_file(required, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"<document/>").unwrap();
        zip.start_file("_rels/.rels", SimpleFileOptions::default())
            .unwrap();
        write!(zip, r#"<Relationships><Relationship Type="https://example.invalid/{kind}" Target="https://example.invalid/file" TargetMode="External"/></Relationships>"#).unwrap();
        let mut file = zip.finish().unwrap();
        file.rewind().unwrap();
        file
    }

    #[test]
    fn rejects_linked_resources_and_wrong_office_types() {
        let required = "ppt/presentation.xml";
        assert!(validate_package(package(required, "image"), required).is_err());
        assert!(validate_package(package("word/document.xml", "hyperlink"), required).is_err());
        assert!(validate_package(package(required, "hyperlink"), required).is_ok());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires LibreOffice and generated Office fixtures"]
    fn converts_real_windows_office_files() {
        let exe = executable(Path::new(&std::env::var_os("LIMBO_TEST_SOFFICE").unwrap())).unwrap();
        let fixtures: PathBuf = std::env::var_os("LIMBO_TEST_OFFICE_FIXTURES")
            .unwrap()
            .into();
        for kind in [Kind::Pptx, Kind::Docx, Kind::Xlsx] {
            let (extension, _, _) = kind.office().unwrap();
            let path = fixtures.join(format!("sample 日本語.{extension}"));
            let before = fs::read(&path).unwrap();
            let mut result = convert(
                exe.clone(),
                File::open(&path).unwrap(),
                kind,
                &AtomicBool::new(false),
            )
            .unwrap_or_else(|error| panic!("{extension}: {error}"));
            assert!(result.size > 1024, "{extension}");
            let mut prefix = [0; 8];
            result.file.rewind().unwrap();
            result.file.read_exact(&mut prefix).unwrap();
            assert!(is_pdf(&prefix), "{extension}");
            assert_eq!(fs::read(&path).unwrap(), before, "{extension}");
        }
    }
}

fn convert(
    exe: PathBuf,
    mut original: File,
    kind: Kind,
    cancel: &AtomicBool,
) -> Result<Converted, String> {
    let (extension, required, filter) = kind.office().ok_or("Expected an Office document.")?;
    let workspace = tempfile::Builder::new()
        .prefix("limbo-office-")
        .tempdir()
        .map_err(err)?;
    let input = workspace.path().join(format!("preview.{extension}"));
    original.seek(SeekFrom::Start(0)).map_err(err)?;
    let limit = 128 * 1024 * 1024;
    if std::io::copy(
        &mut original.take(limit + 1),
        &mut File::create(&input).map_err(err)?,
    )
    .map_err(err)?
        > limit
    {
        return Err("This Office file exceeds the preview size limit.".into());
    }
    validate_package(File::open(&input).map_err(err)?, required)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("Preview canceled.".into());
    }
    let profile = workspace.path().join("profile");
    fs::create_dir_all(profile.join("user")).map_err(err)?;
    fs::write(profile.join("user/registrymodifications.xcu"), PROFILE).map_err(err)?;
    let uri =
        tauri::Url::from_directory_path(&profile).map_err(|_| "Invalid conversion workspace.")?;
    let mut command = Command::new(exe);
    command
        .arg(format!("-env:UserInstallation={uri}"))
        .args([
            "--headless",
            "--nologo",
            "--nodefault",
            "--norestore",
            "--convert-to",
        ])
        .arg(format!("pdf:{filter}"))
        .arg("--outdir")
        .arg(workspace.path())
        .arg(&input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    let status =
        crate::lifecycle::run_converter(command, cancel, Instant::now() + Duration::from_secs(90))?;
    #[cfg(not(windows))]
    let status = command.status().map_err(err)?;
    let mut output = File::open(workspace.path().join("preview.pdf"))
        .map_err(|_| "LibreOffice did not create a preview. Check that the document opens there and is not password-protected.")?;
    let size = output.metadata().map_err(err)?.len();
    let mut header = [0; 8];
    if !status.success()
        || size > 256 * 1024 * 1024
        || output.read_exact(&mut header).is_err()
        || !is_pdf(&header)
    {
        return Err("LibreOffice returned an invalid or oversized PDF preview.".into());
    }
    Ok(Converted {
        file: output,
        size,
        _workspace: workspace,
    })
}

#[tauri::command]
pub(crate) async fn prepare_office(
    app: tauri::AppHandle,
    window: WebviewWindow,
    id: String,
) -> Result<u64, String> {
    let deadline = Instant::now() + Duration::from_secs(95);
    loop {
        let pending = {
            let store = app.state::<Store>();
            let mut sessions = store.sessions.lock().map_err(err)?;
            let session = owned(&mut sessions, &id, &window)?;
            if let Some(result) = &session.preview {
                return Ok(result.size);
            }
            session.conversion.is_some()
        };
        if !pending {
            break;
        }
        if Instant::now() >= deadline {
            return Err("LibreOffice did not finish the preview. Try again.".into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let (original, kind, cancel) = {
        let store = app.state::<Store>();
        let mut sessions = store.sessions.lock().map_err(err)?;
        let session = owned(&mut sessions, &id, &window)?;
        if let Some(result) = &session.preview {
            return Ok(result.size);
        }
        if session.conversion.is_some() {
            return Err("A preview is already being prepared.".into());
        }
        let file = File::open(&session.info.path).map_err(err)?;
        let cancel = Arc::new(AtomicBool::new(false));
        session.conversion = Some(cancel.clone());
        (file, session.info.kind, cancel)
    };
    let token = cancel.clone();
    let shell = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        convert(locate(&shell)?, original, kind, &token)
    })
    .await
    .map_err(err)
    .and_then(|result| result);
    let store = app.state::<Store>();
    let mut sessions = store.sessions.lock().map_err(err)?;
    let session = sessions.get_mut(&id).ok_or("The document was closed.")?;
    session.conversion = None;
    if cancel.load(Ordering::Relaxed) {
        return Err("Preview canceled.".into());
    }
    let preview = result?;
    let size = preview.size;
    session.preview = Some(preview);
    Ok(size)
}

#[tauri::command]
pub(crate) fn cancel_office(
    store: State<Store>,
    window: WebviewWindow,
    id: String,
) -> Result<(), String> {
    let mut sessions = store.sessions.lock().map_err(err)?;
    if let Some(cancel) = &owned(&mut sessions, &id, &window)?.conversion {
        cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}
