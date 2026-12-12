use crate::{atomic_write, err, receive_paths};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};
use tokio::sync::oneshot;

pub(crate) const TITLE: &str = "Limbo Document Reader";
pub(crate) const APP_ID: &str = "io.github.rajsrule.limbo";
const SAVE_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Default)]
pub(crate) struct Lifecycle {
    ui: Mutex<HashSet<String>>,
    failed_webviews: Mutex<HashSet<String>>,
    closing: Mutex<HashSet<String>>,
    saves: Mutex<HashMap<String, (String, oneshot::Sender<Result<(), String>>)>>,
    profile: Mutex<PathBuf>,
    recover: Mutex<bool>,
    lock: Mutex<Option<File>>,
    startup_failed: AtomicBool,
}

#[derive(Serialize, Deserialize)]
struct Launch {
    args: Vec<String>,
    cwd: String,
}

fn local_root() -> Result<PathBuf, String> {
    let root = std::env::var_os("LOCALAPPDATA")
        .ok_or("Windows did not provide a local application-data folder.")?;
    let path = PathBuf::from(root).join("LimboDocumentReader");
    fs::create_dir_all(&path).map_err(err)?;
    Ok(path)
}

pub(crate) fn log(stage: &str) {
    use std::io::Write;
    let Ok(root) = local_root() else {
        return;
    };
    let path = root.join("startup.log");
    if fs::metadata(&path).is_ok_and(|entry| entry.len() > 128 * 1024) {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {stage}", crate::now());
    }
}

#[cfg(windows)]
pub(crate) fn native_error(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let content: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = TITLE.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            content.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub(crate) fn native_error(text: &str) {
    eprintln!("{text}");
}

#[cfg(windows)]
pub(crate) fn set_app_id() {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let id: Vec<u16> = APP_ID.encode_utf16().chain(Some(0)).collect();
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}

pub(crate) fn profile(app: &tauri::AppHandle) -> PathBuf {
    app.state::<Lifecycle>().profile.lock().unwrap().clone()
}

pub(crate) fn claim(app: &tauri::AppHandle) -> Result<bool, String> {
    let root = local_root()?;
    let queue = root.join("launch");
    fs::create_dir_all(&queue).map_err(err)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("instance.lock"))
        .map_err(err)?;
    let mut args: Vec<String> = std::env::args().collect();
    let recover = args.get(1).is_some_and(|arg| arg == "--recover-webview");
    if recover {
        args.remove(1);
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(if recover { 3 } else { 0 });
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                if recover {
                    return Err("Limbo is still shutting down. Reopen it from Start.".into());
                }
                let cwd = std::env::current_dir()
                    .map_err(err)?
                    .to_string_lossy()
                    .into_owned();
                let request = Launch { args, cwd };
                atomic_write(
                    &queue.join(format!("{}.json", uuid::Uuid::new_v4())),
                    &serde_json::to_vec(&request).map_err(err)?,
                )?;
                return Ok(false);
            }
            Err(error) => return Err(err(error)),
        }
    }
    let lifecycle = app.state::<Lifecycle>();
    *lifecycle.lock.lock().unwrap() = Some(lock);
    let profile_setting = root.join("webview-profile");
    let generation = if recover {
        format!("webview-{}", uuid::Uuid::new_v4())
    } else {
        fs::read_to_string(&profile_setting)
            .ok()
            .filter(|name| {
                name.strip_prefix("webview-")
                    .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok())
            })
            .unwrap_or_else(|| "webview".into())
    };
    let mut profile = root.join(&generation);
    let writable = |dir: &std::path::Path| {
        fs::create_dir_all(dir)?;
        tempfile::NamedTempFile::new_in(dir)?;
        Ok::<_, std::io::Error>(())
    };
    if let Err(error) = writable(&profile) {
        log(&format!("WebView2 profile access failed: {error}"));
        let fresh = format!("webview-{}", uuid::Uuid::new_v4());
        profile = root.join(&fresh);
        writable(&profile)
            .map_err(|error| format!("Cannot create a writable WebView2 profile: {error}"))?;
        atomic_write(&profile_setting, fresh.as_bytes())?;
    } else if recover {
        atomic_write(&profile_setting, generation.as_bytes())?;
    }
    *lifecycle.profile.lock().unwrap() = profile;
    *lifecycle.recover.lock().unwrap() = recover;
    let initial = Launch {
        args,
        cwd: std::env::current_dir()
            .map_err(err)?
            .to_string_lossy()
            .into_owned(),
    };
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut first = Some(initial);
        loop {
            if handle.state::<Lifecycle>().ui.lock().unwrap().is_empty()
                || handle.state::<crate::updates::Updates>().is_installing()
            {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
            let pending = first.take();
            let owner = handle.clone();
            let queue = queue.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                if let Some(launch) = pending {
                    receive_paths(&owner, launch.args, &launch.cwd);
                }
                let Ok(entries) = fs::read_dir(queue) else {
                    return;
                };
                for entry in entries
                    .flatten()
                    .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
                    .take(32)
                {
                    let path = entry.path();
                    if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                        continue;
                    }
                    let data = fs::metadata(&path)
                        .ok()
                        .filter(|m| m.len() <= 256 * 1024)
                        .and_then(|_| fs::read(&path).ok());
                    if fs::remove_file(path).is_ok() {
                        if let Some(launch) =
                            data.and_then(|data| serde_json::from_slice::<Launch>(&data).ok())
                        {
                            receive_paths(&owner, launch.args, &launch.cwd);
                        }
                    }
                }
            })
            .await;
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    });
    Ok(true)
}

pub(crate) fn watchdog(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(12)).await;
        if !app.state::<Lifecycle>().ui.lock().unwrap().contains("main") {
            startup_failed(app, "The reader interface did not respond during startup.");
        }
    });
}

#[cfg(windows)]
pub(crate) fn monitor_webview(window: &WebviewWindow) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};
    use windows_core::Interface;

    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    if let Err(error) = window.with_webview(move |view| unsafe {
        let result = view.controller().CoreWebView2().and_then(|core| {
            let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                let mut detail = String::new();
                if let Ok(args2) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
                    let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
                    let mut code = 0;
                    if args2.Reason(&mut reason).is_ok() && args2.ExitCode(&mut code).is_ok() {
                        detail = format!(" reason={} exit=0x{:08x}", reason.0, code as u32);
                    }
                }
                let mut module = String::new();
                if let Ok(args3) = args.cast::<ICoreWebView2ProcessFailedEventArgs3>() {
                    let mut path = windows_core::PWSTR::null();
                    if args3.FailureSourceModulePath(&mut path).is_ok() && !path.is_null() {
                        let path = webview2_com::take_pwstr(path);
                        if let Some(name) = std::path::Path::new(&path).file_name() {
                            module = name.to_string_lossy().into_owned();
                        }
                    }
                }
                log(&format!(
                    "WebView2 process failed: window={label} kind={}{detail} module={module}",
                    kind.0
                ));
                if matches!(
                    kind,
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                ) {
                    let app = app.clone();
                    let label = label.clone();
                    // Let WebView2 finish delivering the event before using its window.
                    tauri::async_runtime::spawn(async move {
                        webview_failed(&app, &label, &module);
                    });
                }
                Ok(())
            }));
            let mut token = 0;
            core.add_ProcessFailed(&handler, &mut token)
        });
        if let Err(error) = result {
            log(&format!(
                "Could not subscribe to WebView2 failures: {error}"
            ));
        }
    }) {
        log(&format!(
            "Could not access the WebView2 controller: {error}"
        ));
    }
}

#[cfg(not(windows))]
pub(crate) fn monitor_webview(_window: &WebviewWindow) {}

#[cfg(windows)]
fn webview_failed(app: &tauri::AppHandle, label: &str, module: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let state = app.state::<Lifecycle>();
    let ready = state.ui.lock().unwrap().contains(label);
    let help = if module.eq_ignore_ascii_case("RTSSHooks64.dll")
        || module.eq_ignore_ascii_case("RTSSHooks.dll")
    {
        "RivaTuner Statistics Server's overlay was involved. In RTSS, set Application detection level to None for msedgewebview2.exe, then reopen Limbo."
    } else {
        "If this keeps happening, try excluding msedgewebview2.exe from any FPS overlays before reopening Limbo."
    };
    if !ready {
        if label == "main" {
            startup_failed(
                app.clone(),
                &format!("WebView2 stopped during startup.\n\n{help}"),
            );
        } else {
            let _ = window.destroy();
        }
        return;
    }
    if !state.failed_webviews.lock().unwrap().insert(label.into()) {
        return;
    }
    app.dialog()
        .message(format!(
            "WebView2 stopped displaying this Limbo window. Your last saved drafts are still available.\n\n{help}\n\nStartup log: %LOCALAPPDATA%\\LimboDocumentReader\\startup.log"
        ))
        .title(TITLE)
        .parent(&window)
        .buttons(MessageDialogButtons::OkCustom("Close window".into()))
        .show(move |_| {
            let _ = window.destroy();
        });
}

pub(crate) fn startup_failed(app: tauri::AppHandle, message: &str) {
    let state = app.state::<Lifecycle>();
    if state.startup_failed.swap(true, Ordering::AcqRel) {
        return;
    }
    log(message);
    let recovered = *state.recover.lock().unwrap();
    let help =
        format!("{message}\n\nStartup log: %LOCALAPPDATA%\\LimboDocumentReader\\startup.log");
    let dialog = app.dialog().message(help).title(TITLE);
    if recovered {
        dialog
            .buttons(MessageDialogButtons::OkCustom("Close".into()))
            .show(move |_| app.exit(1));
        return;
    }
    dialog
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Try fresh profile".into(),
            "Close".into(),
        ))
        .show_with_result(move |choice| {
            if choice == MessageDialogResult::Custom("Try fresh profile".into())
                || choice == MessageDialogResult::Ok
            {
                let result = std::env::current_exe().and_then(|exe| {
                    std::process::Command::new(exe)
                        .arg("--recover-webview")
                        .args(std::env::args_os().skip(1))
                        .spawn()
                });
                if let Err(error) = result {
                    native_error(&format!("Could not restart Limbo: {error}"));
                }
            }
            app.exit(1);
        });
}

#[tauri::command]
pub(crate) fn ui_ready(window: WebviewWindow, state: State<Lifecycle>) -> Result<(), String> {
    state
        .ui
        .lock()
        .map_err(err)?
        .insert(window.label().to_string());
    if let Err(error) = window.show() {
        state.ui.lock().unwrap().remove(window.label());
        return Err(err(error));
    }
    if window.label() == "main" {
        log("main UI ready");
    }
    Ok(())
}

async fn save_window(window: &WebviewWindow) -> Result<(), String> {
    let state = window.state::<Lifecycle>();
    let label = window.label().to_owned();
    let ticket = uuid::Uuid::new_v4().to_string();
    let (send, recv) = oneshot::channel();
    {
        let mut pending = state.saves.lock().map_err(err)?;
        if pending.contains_key(&label) {
            return Err("Another save is already running.".into());
        }
        pending.insert(label.clone(), (ticket.clone(), send));
    }
    let result = match window.emit_to(window.label(), "limbo-save-window", &ticket) {
        Ok(()) => match tokio::time::timeout(SAVE_TIMEOUT, recv).await {
            Ok(Ok(result)) => result,
            _ => Err("The reader did not finish saving in time.".into()),
        },
        Err(error) => Err(err(error)),
    };
    let mut pending = state.saves.lock().map_err(err)?;
    if pending
        .get(&label)
        .is_some_and(|(current, _)| current == &ticket)
    {
        pending.remove(&label);
    }
    result
}

#[tauri::command]
pub(crate) fn save_finished(
    state: State<Lifecycle>,
    window: WebviewWindow,
    ticket: String,
    error: Option<String>,
) {
    let mut pending = state.saves.lock().unwrap();
    if pending
        .get(window.label())
        .is_some_and(|(expected, _)| *expected == ticket)
    {
        if let Some((_, send)) = pending.remove(window.label()) {
            let _ = send.send(error.map_or(Ok(()), Err));
        }
    }
}

pub(crate) async fn save_all(app: &tauri::AppHandle) -> Result<(), String> {
    let windows = app.webview_windows();
    let state = app.state::<Lifecycle>();
    if windows
        .keys()
        .any(|label| state.failed_webviews.lock().unwrap().contains(label))
    {
        return Err("Close the failed reader window before updating.".into());
    }
    if windows
        .keys()
        .any(|label| !state.ui.lock().unwrap().contains(label))
    {
        return Err("A Limbo window is still opening. Try again when it is ready.".into());
    }
    let mut saves = Vec::new();
    for window in windows.into_values() {
        saves.push(tauri::async_runtime::spawn(async move {
            save_window(&window).await
        }));
    }
    let mut first_error = None;
    for save in saves {
        if let Err(error) = save.await.map_err(err).and_then(|result| result) {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

pub(crate) fn release_ui(app: &tauri::AppHandle) {
    let _ = app.emit("limbo-save-release", ());
}

pub(crate) fn on_close(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    let state = window.state::<Lifecycle>();
    let label = window.label().to_owned();
    if state.failed_webviews.lock().unwrap().contains(&label)
        || !state.ui.lock().unwrap().contains(&label)
    {
        return;
    }
    api.prevent_close();
    if window.state::<crate::updates::Updates>().is_installing()
        || !state.closing.lock().unwrap().insert(label.clone())
    {
        return;
    }
    let Some(webview) = window.app_handle().get_webview_window(&label) else {
        let _ = window.destroy();
        return;
    };
    tauri::async_runtime::spawn(async move {
        match save_window(&webview).await {
            Ok(()) => {
                let _ = webview.destroy();
            }
            Err(error) => {
                if webview
                    .state::<Lifecycle>()
                    .failed_webviews
                    .lock()
                    .unwrap()
                    .contains(&label)
                {
                    return;
                }
                let app = webview.app_handle().clone();
                app.dialog()
                    .message(format!(
                        "Limbo could not save the latest changes.\n\n{error}"
                    ))
                    .title(TITLE)
                    .parent(&webview)
                    .buttons(MessageDialogButtons::OkCancelCustom(
                        "Close with last saved draft".into(),
                        "Keep open".into(),
                    ))
                    .show_with_result(move |choice| {
                        if choice
                            == MessageDialogResult::Custom("Close with last saved draft".into())
                            || choice == MessageDialogResult::Ok
                        {
                            let _ = webview.destroy();
                        } else {
                            webview
                                .state::<Lifecycle>()
                                .closing
                                .lock()
                                .unwrap()
                                .remove(&label);
                            let _ = webview.emit_to(webview.label(), "limbo-save-release", ());
                        }
                    });
            }
        }
    });
}

pub(crate) fn destroyed(app: &tauri::AppHandle, label: &str) {
    let state = app.state::<Lifecycle>();
    state.ui.lock().unwrap().remove(label);
    state.failed_webviews.lock().unwrap().remove(label);
    state.closing.lock().unwrap().remove(label);
    state.saves.lock().unwrap().remove(label);
}

#[cfg(windows)]
pub(crate) fn run_converter(
    mut command: std::process::Command,
    cancel: &std::sync::atomic::AtomicBool,
    deadline: std::time::Instant,
) -> Result<std::process::ExitStatus, String> {
    use std::{
        os::windows::{io::AsRawHandle, process::CommandExt},
        sync::atomic::Ordering,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{JobObjects::*, Threading::CREATE_NO_WINDOW},
    };
    struct Job(HANDLE);
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    let job = Job(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) });
    if job.0.is_null() {
        return Err(err(std::io::Error::last_os_error()));
    }
    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if unsafe {
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as _,
            std::mem::size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(err(std::io::Error::last_os_error()));
    }
    let mut child = command
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(err)?;
    if unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle() as HANDLE) } == 0 {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Could not isolate the LibreOffice conversion process.".into());
    }
    loop {
        if cancel.load(Ordering::Relaxed) || std::time::Instant::now() >= deadline {
            unsafe {
                TerminateJobObject(job.0, 1);
            }
            let _ = child.wait();
            return Err(if cancel.load(Ordering::Relaxed) {
                "Preview canceled."
            } else {
                "LibreOffice timed out while creating the preview."
            }
            .into());
        }
        if let Some(status) = child.try_wait().map_err(err)? {
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
