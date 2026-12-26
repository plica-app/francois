//! `francois:cohorte:tickets`, `check`, `ticket`, `act`, `answer`, `decide`, the event, and the app
//! wiring (start, refresh, stop).

use super::act::{self, Acting, CohorteAction};
use super::answer::{self, CohorteAnswer};
use super::command::Host;
use super::decide::{CohorteDecision, CohorteTerminal, Found, Offer, Shells};
use super::elsewhere::Candidate;
use super::folder::{self, AccountFolder, ProjectInput};
use super::{
    command, read, stream, CohorteEvent, CohorteSnapshot, CohorteTicketDetail, GroupKey, Hub,
    Member,
};
use crate::ipc::{err, ok, AppError, ErrorCode, IpcResult};
use crate::shell::ShellOwner;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};

/// francois:cohorte:event → francois://cohorte/event.
const EVENT_CHANNEL: &str = "francois://cohorte/event";

#[derive(Default)]
pub struct CohorteState(OnceLock<Running>, Acting);

struct Running {
    hub: Arc<Hub>,
    /// Asks for a new plan; `true` when a *check* asks.
    changed: Sender<bool>,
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

/// francois:cohorte:check — the screen opened, or *Look again*. Starts work, waits for none.
#[tauri::command(async)]
pub fn cohorte_check(state: State<'_, CohorteState>) -> IpcResult<()> {
    if let Some(running) = state.0.get() {
        running.check(std::time::Instant::now());
    }
    ok(())
}

impl Running {
    /// FR-5. The plan is also worked out again, off this thread: a project may have gained
    /// Cohorte's files since, which no registry change announces.
    fn check(&self, now: std::time::Instant) {
        if self.hub.check_at(now) {
            let _ = self.changed.send(true);
        }
    }
}

/// Applies `plan` now and after each change, until the sender is gone.
fn keep_planned(
    hub: &Arc<Hub>,
    changes: &Receiver<bool>,
    plan: impl Fn() -> (BTreeMap<GroupKey, Vec<Member>>, Vec<Candidate>),
) {
    let mut after_check = false;
    loop {
        // Only what was asked before this plan is worked out counts as covered by it.
        while let Ok(check) = changes.try_recv() {
            after_check |= check;
        }
        let (groups, accounts) = plan();
        hub.apply_plan(groups, accounts, after_check);
        match changes.recv() {
            Ok(check) => after_check = check,
            Err(_) => break,
        }
    }
}

/// francois:cohorte:ticket — one short `cohorte` run for the chosen ticket.
#[tauri::command]
pub async fn cohorte_ticket(
    app: AppHandle,
    project_id: String,
    id: String,
) -> IpcResult<CohorteTicketDetail> {
    crate::ipc::blocking(move || match hub_of(&app) {
        Some(hub) => read::ticket(&hub, &project_id, &id)
            .map(|mut detail| {
                detail.terminal = hub.terminals.current(&AppShells(app), &project_id, &id);
                detail
            })
            .into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// francois:cohorte:act — one action on the chosen ticket; answers when Cohorte has.
#[tauri::command]
pub async fn cohorte_act(
    app: AppHandle,
    project_id: String,
    id: String,
    action: CohorteAction,
) -> IpcResult<()> {
    let found = app
        .try_state::<CohorteState>()
        .and_then(|s| Some((s.0.get()?.hub.clone(), s.1.clone())));
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => act::act(&hub, &acting, &project_id, &id, action).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// The `shell` domain, as the terminals use it.
struct AppShells(AppHandle);

impl Shells for AppShells {
    fn alive(&self, shell_id: &str) -> Option<bool> {
        crate::shell::shell_alive(&self.0, shell_id)
    }

    fn open(
        &self,
        project_id: &str,
        ticket: &str,
        found: &Found,
        args: &[String],
    ) -> Result<String, AppError> {
        let program = command::terminal_program(&found.key, &found.root, args, &Host::current())?;
        let owner = ShellOwner::Cohorte {
            project_id: project_id.into(),
            ticket_id: ticket.into(),
        };
        crate::shell::open_program(&self.0, owner, program)
    }

    fn close(&self, shell_id: &str) {
        crate::shell::close_shell(&self.0, shell_id);
    }
}

fn hub_of(app: &AppHandle) -> Option<Arc<Hub>> {
    app.try_state::<CohorteState>()
        .and_then(|s| s.0.get().map(|running| running.hub.clone()))
}

/// francois:cohorte:decide — opens the ticket's terminal on this decision. Decides nothing.
#[tauri::command]
pub async fn cohorte_decide(
    app: AppHandle,
    project_id: String,
    id: String,
    decision: CohorteDecision,
) -> IpcResult<CohorteTerminal> {
    crate::ipc::blocking(move || {
        let Some(hub) = hub_of(&app) else {
            return err(ErrorCode::InvalidInput, "no such Cohorte ticket");
        };
        let shells = AppShells(app);
        hub.terminals
            .decide(&shells, &project_id, &id, decision, || {
                let (found, detail) = read::reading(&hub, &project_id, &id)?;
                Ok(Offer {
                    found,
                    decisions: detail.decisions,
                })
            })
            .into()
    })
    .await
}

/// francois:cohorte:answer — one answer in the user's words; answers when Cohorte has.
#[tauri::command]
pub async fn cohorte_answer(
    app: AppHandle,
    project_id: String,
    id: String,
    answer: CohorteAnswer,
    words: String,
    asked_at: Option<u64>,
) -> IpcResult<()> {
    let found = app
        .try_state::<CohorteState>()
        .and_then(|s| Some((s.0.get()?.hub.clone(), s.1.clone())));
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            let ticket = (project_id.as_str(), id.as_str());
            answer::answer(&hub, &acting, ticket, answer, &words, asked_at).into()
        }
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

/// The places FR-4 may look: every Claude account, in registry order.
fn candidates(app: &AppHandle) -> Vec<Candidate> {
    let builtin = dirs::home_dir().map(|home| home.join(".claude").to_string_lossy().into_owned());
    crate::account::claude_folders(app)
        .into_iter()
        .map(|(id, folder)| Candidate::new(&id, folder, builtin.as_deref()))
        .collect()
}

/// Called once, after the project and account registries have loaded.
pub fn start(app: &AppHandle) {
    let events = app.clone();
    let hub = Hub::new(
        Box::new(|key| {
            let key = key.clone();
            Arc::new(move || command::watch_command(&key))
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
    std::thread::spawn(move || {
        keep_planned(&hub, &changes, || {
            let plan = folder::plan(
                &projects_of(&app),
                &crate::account::default_account_id(&app),
                &|id| account_folder(&app, id),
            );
            (plan, candidates(&app))
        })
    });
}

/// FR-6: the registries changed. Never blocks — callers hold their registry lock.
pub fn refresh(app: &AppHandle) {
    if let Some(running) = app
        .try_state::<CohorteState>()
        .as_ref()
        .and_then(|s| s.0.get())
    {
        let _ = running.changed.send(false);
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

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_project_that_gains_cohortes_files_appears_after_a_check() {
        let fake = FakeCohorte::new("replan", SERVE);
        fake.set_hello(&hello("/w/elsewhere", &[]));
        let launch = fake.launch();
        let hub = Hub::new(
            Box::new(move |_| launch.clone()),
            Box::new(|_| {}),
            patient_timing(),
        );
        let project = TempDir::new("setup");
        let root = project.path("");
        let plans = Arc::new(AtomicUsize::new(0));
        let (changed, changes) = std::sync::mpsc::channel();
        let running = Running {
            hub: hub.clone(),
            changed,
        };
        let counted = plans.clone();
        let planner = std::thread::spawn(move || {
            keep_planned(&hub, &changes, || {
                let input = ProjectInput {
                    id: "a".into(),
                    name: "a".into(),
                    root: root.clone(),
                    cohorte_dir: None,
                    account_id: None,
                };
                let plan = folder::plan(&[input], "default", &|_| AccountFolder::BuiltIn);
                counted.fetch_add(1, Ordering::SeqCst);
                (plan, Vec::new())
            })
        });
        eventually(|| plans.load(Ordering::SeqCst) == 1);
        assert!(running.hub.snapshot().projects.is_empty());

        project.write("PIPELINE.md", "");
        project.write(".claude/pipeline.json", "{}");
        running.check(std::time::Instant::now());
        eventually(|| running.hub.snapshot().projects.len() == 1);

        running.hub.stop_all();
        drop(running);
        planner.join().unwrap();
    }

    #[test]
    fn a_project_a_check_detects_is_looked_for_in_the_other_accounts() {
        let project = TempDir::new("detected");
        let root = project.path("");
        // As Cohorte reports it: symlinks resolved, without Windows' verbatim prefix.
        let reported = std::fs::canonicalize(&root).unwrap();
        let reported = reported.to_string_lossy();
        let own = FakeCohorte::new("detected-own", SERVE);
        own.set_hello(&hello("/w/elsewhere", &["x"]));
        let work = FakeCohorte::new("detected-work", SERVE);
        work.set_hello(&hello(reported.trim_start_matches(r"\\?\"), &["a-1"]));
        let (own, work) = (own.launch(), work.launch());
        let hub = Hub::new(
            Box::new(move |key| match key.folder {
                Some(_) => work.clone(),
                None => own.clone(),
            }),
            Box::new(|_| {}),
            patient_timing(),
        );
        let plans = Arc::new(AtomicUsize::new(0));
        let (changed, changes) = std::sync::mpsc::channel();
        let running = Running {
            hub: hub.clone(),
            changed,
        };
        let counted = plans.clone();
        let planner = std::thread::spawn(move || {
            keep_planned(&hub, &changes, || {
                let input = ProjectInput {
                    id: "a".into(),
                    name: "a".into(),
                    root: root.clone(),
                    cohorte_dir: None,
                    account_id: None,
                };
                let plan = folder::plan(&[input], "default", &|_| AccountFolder::BuiltIn);
                counted.fetch_add(1, Ordering::SeqCst);
                let work = Candidate::new("work", Some("/work".into()), None);
                (plan, vec![work])
            })
        });
        eventually(|| plans.load(Ordering::SeqCst) == 1);

        project.write("PIPELINE.md", "");
        project.write(".claude/pipeline.json", "{}");
        running.check(std::time::Instant::now());
        eventually(|| {
            running.hub.snapshot().projects.iter().any(|p| {
                matches!(
                    p.problem,
                    Some(super::super::CohorteProblem::OtherAccount { .. })
                )
            })
        });

        running.hub.stop_all();
        drop(running);
        planner.join().unwrap();
    }
}
