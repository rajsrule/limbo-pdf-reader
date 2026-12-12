use crate::{err, lifecycle};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{ipc::Channel, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub(crate) struct Updates {
    available: Mutex<Option<Update>>,
    busy: AtomicBool,
    installing: AtomicBool,
}

impl Updates {
    pub fn is_installing(&self) -> bool {
        self.installing.load(Ordering::Acquire)
    }
}

struct Busy<'a>(&'a AtomicBool);
impl<'a> Busy<'a> {
    fn acquire(flag: &'a AtomicBool) -> Result<Self, String> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self(flag))
            .map_err(|_| "An update action is already running.".into())
    }
}
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Serialize)]
pub(crate) struct Available {
    version: String,
    notes: String,
}

#[tauri::command]
pub(crate) async fn check_update(app: tauri::AppHandle) -> Result<Option<Available>, String> {
    let state = app.state::<Updates>();
    let _busy = Busy::acquire(&state.busy)?;
    *state.available.lock().map_err(err)? = None;
    let bundled = crate::office::bundled(&app).is_some();
    let (manifest, installer) = if bundled {
        ("latest-full.json", "Limbo-Full-Setup.exe")
    } else {
        ("latest.json", "Limbo-Setup.exe")
    };
    let endpoint =
        format!("https://github.com/rajsrule/limbo-pdf-reader/releases/latest/download/{manifest}");
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint.parse().map_err(err)?])
        .map_err(err)?
        .timeout(Duration::from_secs(15))
        .version_comparator(|current, release| {
            release.version.pre.is_empty() && release.version > current
        })
        .build()
        .map_err(err)?;
    let Some(update) = updater
        .check()
        .await
        .map_err(|error| format!("Could not check GitHub for updates: {error}"))?
    else {
        return Ok(None);
    };
    let expected = format!(
        "https://github.com/rajsrule/limbo-pdf-reader/releases/download/v{}/{installer}",
        update.version
    );
    if update.download_url.as_str() != expected {
        return Err("GitHub returned an unexpected installer location.".into());
    }
    let result = Available {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
    };
    *state.available.lock().map_err(err)? = Some(update);
    Ok(Some(result))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Progress {
    phase: &'static str,
    received: usize,
    total: Option<u64>,
}

#[tauri::command]
pub(crate) async fn install_update(
    app: tauri::AppHandle,
    progress: Channel<Progress>,
) -> Result<(), String> {
    let state = app.state::<Updates>();
    let _busy = Busy::acquire(&state.busy)?;
    let mut update = state
        .available
        .lock()
        .map_err(err)?
        .clone()
        .ok_or("Check for updates first.")?;
    update.timeout = Some(Duration::from_secs(1800));
    let mut received = 0usize;
    let installer = update
        .download(
            |count, total| {
                received += count;
                let _ = progress.send(Progress {
                    phase: "download",
                    received,
                    total,
                });
            },
            || {},
        )
        .await
        .map_err(|error| format!("Could not download or verify the update: {error}"))?;
    let _installing = Busy::acquire(&state.installing)?;
    let _ = progress.send(Progress {
        phase: "save",
        received,
        total: None,
    });
    let result = async {
        lifecycle::save_all(&app).await?;
        let _ = progress.send(Progress {
            phase: "install",
            received,
            total: None,
        });
        tauri::async_runtime::spawn_blocking(move || update.install(installer))
            .await
            .map_err(err)?
            .map_err(err)
    }
    .await;
    if result.is_err() {
        lifecycle::release_ui(&app);
    }
    result
}
