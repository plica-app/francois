//! `francois:cohorte:tickets`, the event, and the app wiring (start, refresh, stop).

use super::folder::{self, AccountFolder, ProjectInput};
use super::{read, stream, CohorteEvent, CohorteSnapshot, CohorteTicketDetail, Hub};
use crate::ipc::{err, ok, ErrorCode, IpcResult};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};

/// francois:cohorte:event → francois://cohorte/event.
const EVENT_CHANNEL: &str = "francois://cohorte/event";

#[derive(Default)]
pub struct CohorteState(OnceLock<Running>);

struct Running {
    hub: Arc<Hub>,
    changed: Sender<()>,
}

/// Last known state: spawns nothing, never waits.
#[tauri::command(async)]
pub fn cohorte_tickets(state: State<'_, CohorteState>) -> IpcResult<CohorteSnapshot> {
    ok(state
        .0
        .get()
        .map(|running| running.hub.snapshot())
        .unwrap_or_default())
}

/// francois:cohorte:ticket — one short `cohorte` run for the chosen ticket.
#[tauri::command]
pub async fn cohorte_ticket(
    app: AppHandle,
    project_id: String,
    id: String,
) -> IpcResult<CohorteTicketDetail> {
    let hub = app
        .try_state::<CohorteState>()
        .and_then(|s| s.0.get().map(|running| running.hub.clone()));
    crate::ipc::blocking(move || match hub {
        Some(hub) => read::ticket(&hub, &project_id, &id).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

fn projects_of(app: &AppHandle) -> Vec<ProjectInput> {
    crate::project::folder_rows(app)
        .into_iter()
        .map(|row| ProjectInput {
            id: row.id,
            name: row.name,
            root: row.root,
            cohorte_dir: row.cohorte_dir,
            account_id: row.account_id,
        })
        .collect()
}

fn account_folder(app: &AppHandle, id: &str) -> AccountFolder {
    if id == crate::account::DEFAULT_ACCOUNT_ID {
        return AccountFolder::BuiltIn;
    }
    crate::account::claude_config_dir_of(app, id)
        .map(AccountFolder::Claude)
        .unwrap_or(AccountFolder::Other)
}

/// Called once, after the project and account registries have loaded.
pub fn start(app: &AppHandle) {
    let events = app.clone();
    let hub = Hub::new(
        Box::new(|key| {
            let key = key.clone();
            Arc::new(move || stream::watch_command(&key))
        }),
        Box::new(move |snapshot| {
            let _ = events.emit(
                EVENT_CHANNEL,
                CohorteEvent::Snapshot {
                    snapshot: snapshot.clone(),
                },
            );
        }),
        stream::Timing::default(),
    );
    let (changed, changes) = std::sync::mpsc::channel();
    let Some(state) = app.try_state::<CohorteState>() else {
        return;
    };
    if state
        .0
        .set(Running {
            hub: hub.clone(),
            changed,
        })
        .is_err()
    {
        return;
    }
    // Its own thread: finding out who uses Cohorte stats every root, and a dead share blocks.
    let app = app.clone();
    std::thread::spawn(move || loop {
        while changes.try_recv().is_ok() {}
        let plan = folder::plan(
            &projects_of(&app),
            &crate::account::default_account_id(&app),
            &|id| account_folder(&app, id),
        );
        hub.apply(plan);
        if changes.recv().is_err() {
            break;
        }
    });
}

/// FR-6: the registries changed. Never blocks — callers hold their registry lock.
pub fn refresh(app: &AppHandle) {
    if let Some(running) = app
        .try_state::<CohorteState>()
        .as_ref()
        .and_then(|s| s.0.get())
    {
        let _ = running.changed.send(());
    }
}

/// App exit: returns once every `cohorte` process is gone.
pub fn stop_all(app: &AppHandle) {
    if let Some(running) = app
        .try_state::<CohorteState>()
        .as_ref()
        .and_then(|s| s.0.get())
    {
        running.hub.stop_all();
    }
}
