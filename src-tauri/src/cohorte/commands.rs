//! `francois:cohorte:tickets`, `check`, `ticket`, `act`, `answer`, `answerQuestion`, `decide`,
//! `startDecision`, `endDecision`,
//! `epic`, `epicAct`, `startTalk`, `replyTalk`, `dropTalk`, `folders`, `ticketMore`, `fileDiff`,
//! `repair`, the event, and the app wiring (start, refresh, stop).

use super::act::{self, Acting, CohorteAction};
use super::answer::{self, CohorteAnswer};
use super::answer_question::{self, CohorteQuestionAnswer};
use super::ask;
use super::command::Host;
use super::confirm::{self, CohorteDecisionStep, Decision, Env};
use super::decide::{allowed, CohorteDecision, CohorteTerminal, Found, Offer, Shells};
use super::elsewhere::Candidate;
use super::folder::{self, AccountFolder, ProjectInput};
use super::log::{self, Follows};
use super::offer::Sources;
use super::{
    changes, command, epic, read, repair, stream, sync, CohorteEpicAction, CohorteEpicDetail,
    CohorteEvent, CohorteFileDiff, CohorteFolders, CohorteSnapshot, CohorteTicketDetail,
    CohorteTicketMore, Hub, Plan,
};
use crate::ipc::{err, ok, AppError, ErrorCode, IpcResult};
use crate::shell::ShellOwner;
use serde::Serialize;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};

/// francois:cohorte:event → francois://cohorte/event.
const EVENT_CHANNEL: &str = "francois://cohorte/event";

#[derive(Default)]
pub struct CohorteState(OnceLock<Running>, Acting, Follows);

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
fn keep_planned(hub: &Arc<Hub>, changes: &Receiver<bool>, plan: impl Fn() -> Plan) {
    let mut after_check = false;
    loop {
        // Only what was asked before this plan is worked out counts as covered by it.
        while let Ok(check) = changes.try_recv() {
            after_check |= check;
        }
        hub.apply_plan(plan(), after_check);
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

/// francois:cohorte:ticketMore — what `ticket show --detail` adds to a ticket.
#[tauri::command]
pub async fn cohorte_ticket_more(
    app: AppHandle,
    project_id: String,
    id: String,
) -> IpcResult<CohorteTicketMore> {
    crate::ipc::blocking(move || match hub_of(&app) {
        Some(hub) => changes::ticket_more(&hub, &project_id, &id).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// francois:cohorte:fileDiff — the diff of one file the ticket changed.
#[tauri::command]
pub async fn cohorte_file_diff(
    app: AppHandle,
    project_id: String,
    id: String,
    path: String,
) -> IpcResult<CohorteFileDiff> {
    crate::ipc::blocking(move || match hub_of(&app) {
        Some(hub) => changes::file_diff(&hub, &project_id, &id, &path).into(),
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
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => act::act(&hub, &acting, &project_id, &id, action).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// francois:cohorte:sync — asks Cohorte to read the tracker again. Returns at once; progress and
/// results come as snapshots.
#[tauri::command(async)]
pub fn cohorte_sync(state: State<'_, CohorteState>, project_id: Option<String>) -> IpcResult<()> {
    match state.0.get() {
        Some(running) => running.hub.sync(project_id.as_deref()).into(),
        None => err(ErrorCode::InvalidInput, "no project to sync"),
    }
}

/// francois:cohorte:epic — two short `cohorte` runs for the chosen epic.
#[tauri::command]
pub async fn cohorte_epic(
    app: AppHandle,
    project_id: String,
    id: String,
) -> IpcResult<CohorteEpicDetail> {
    crate::ipc::blocking(move || match hub_of(&app) {
        Some(hub) => epic::epic(&hub, &project_id, &id).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte epic"),
    })
    .await
}

/// francois:cohorte:epicAct — one action on the epic's run; answers when Cohorte has.
#[tauri::command]
pub async fn cohorte_epic_act(
    app: AppHandle,
    project_id: String,
    id: String,
    action: CohorteEpicAction,
) -> IpcResult<()> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => epic::epic_act(&hub, &acting, &project_id, &id, action).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte epic"),
    })
    .await
}

/// francois:cohorte:followLog — follows the ticket's log, ending the follow before it.
#[tauri::command]
pub async fn cohorte_follow_log(
    app: AppHandle,
    project_id: String,
    id: String,
    follow_id: String,
) -> IpcResult<()> {
    crate::ipc::blocking(move || {
        let Some((hub, follows)) = app
            .try_state::<CohorteState>()
            .and_then(|s| Some((s.0.get()?.hub.clone(), s.2.clone())))
        else {
            return err(ErrorCode::InvalidInput, "no such Cohorte ticket");
        };
        let events = app.clone();
        let emit = move |event| {
            let _ = events.emit(EVENT_CHANNEL, event);
        };
        let commands = &command::command;
        log::follow_log(&hub, &follows, &project_id, &id, &follow_id, commands, emit).into()
    })
    .await
}

/// francois:cohorte:unfollowLog — ends that follow, its process tree included.
#[tauri::command]
pub async fn cohorte_unfollow_log(app: AppHandle, follow_id: String) -> IpcResult<()> {
    crate::ipc::blocking(move || {
        if let Some(state) = app.try_state::<CohorteState>() {
            state.2.unfollow(&follow_id);
        }
        ok(())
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
        hub.confirms.close(&project_id, &id);
        hub.terminals
            .decide(&shells, &project_id, &id, decision, || {
                let (found, detail) = read::reading(&hub, &project_id, &id)?;
                Ok(Offer {
                    found,
                    decisions: allowed(&detail),
                })
            })
            .into()
    })
    .await
}

/// francois:cohorte:startDecision — runs a decision up to Cohorte's confirmation.
#[tauri::command]
pub async fn cohorte_start_decision(
    app: AppHandle,
    project_id: String,
    id: String,
    decision: CohorteDecision,
    words: Option<String>,
    asked_at: Option<u64>,
) -> IpcResult<CohorteDecisionStep> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            let request = Decision {
                project_id: &project_id,
                id: &id,
                decision,
                words: words.as_deref(),
                asked_at,
            };
            confirm::start(&deciding(&hub, &acting), &request).into()
        }
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// francois:cohorte:endDecision — the user's click on a confirmation, or Cancel.
#[tauri::command]
pub async fn cohorte_end_decision(
    app: AppHandle,
    token: String,
    confirm: bool,
) -> IpcResult<Option<CohorteDecisionStep>> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => confirm::end(&deciding(&hub, &acting), &token, confirm).into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

fn deciding<'a>(hub: &'a Hub, acting: &'a Acting) -> Env<'a> {
    Env {
        hub,
        acting,
        commands: &command::command,
        launch: &confirm::launch,
        rules: confirm::RULES,
    }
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
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            let ticket = (project_id.as_str(), id.as_str());
            answer::answer(&hub, &acting, ticket, answer, &words, asked_at).into()
        }
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// francois:cohorte:answerQuestion — one request of a stage, answered whole.
#[tauri::command]
pub async fn cohorte_answer_question(
    app: AppHandle,
    project_id: String,
    id: String,
    request: String,
    answers: Vec<CohorteQuestionAnswer>,
) -> IpcResult<()> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            let ticket = (project_id.as_str(), id.as_str());
            answer_question::answer_question(&hub, &acting, ticket, &request, &answers).into()
        }
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// francois:cohorte:repair — lets Cohorte repair the red checks; answers when Cohorte has.
#[tauri::command]
pub async fn cohorte_repair(
    app: AppHandle,
    project_id: String,
    id: String,
    pr: u64,
) -> IpcResult<()> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            let ticket = (project_id.as_str(), id.as_str());
            repair::repair(&hub, &acting, ticket, pr).into()
        }
        None => err(ErrorCode::InvalidInput, "no such Cohorte ticket"),
    })
    .await
}

/// The hub and the turns, once the domain is running.
fn running_of(app: &AppHandle) -> Option<(Arc<Hub>, Acting)> {
    app.try_state::<CohorteState>()
        .and_then(|s| Some((s.0.get()?.hub.clone(), s.1.clone())))
}

/// `francois:cohorte:startTalk`'s answer.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StartedTalk {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

/// francois:cohorte:startTalk — sends a need to the product owner; answers when Cohorte has.
#[tauri::command]
pub async fn cohorte_start_talk(
    app: AppHandle,
    project_id: String,
    need: String,
) -> IpcResult<StartedTalk> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => ask::start(&hub, &acting, &project_id, &need)
            .map(|run_id| StartedTalk { run_id })
            .into(),
        None => err(ErrorCode::InvalidInput, "no such Cohorte project"),
    })
    .await
}

/// francois:cohorte:replyTalk — one reply in the user's words.
#[tauri::command]
pub async fn cohorte_reply_talk(
    app: AppHandle,
    project_id: String,
    run_id: String,
    words: String,
    asked_at: Option<u64>,
) -> IpcResult<()> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            let talk = (project_id.as_str(), run_id.as_str());
            ask::reply(&hub, &acting, talk, &words, asked_at).into()
        }
        None => err(ErrorCode::InvalidInput, "no such Cohorte conversation"),
    })
    .await
}

/// francois:cohorte:dropTalk.
#[tauri::command]
pub async fn cohorte_drop_talk(
    app: AppHandle,
    project_id: String,
    run_id: String,
) -> IpcResult<()> {
    let found = running_of(&app);
    crate::ipc::blocking(move || match found {
        Some((hub, acting)) => {
            ask::drop_talk(&hub, &acting, (project_id.as_str(), run_id.as_str())).into()
        }
        None => err(ErrorCode::InvalidInput, "no such Cohorte conversation"),
    })
    .await
}

/// francois:cohorte:folders — the folders of this computer to offer for a project.
#[tauri::command]
pub async fn cohorte_folders(app: AppHandle, project_id: String) -> IpcResult<CohorteFolders> {
    let hub = hub_of(&app);
    crate::ipc::blocking(move || {
        let Some(sources) = offer_sources(&app, &project_id) else {
            return err(ErrorCode::ProjectNotFound, "no such project");
        };
        let folders = hub.map(|hub| hub.offer(&sources)).unwrap_or_default();
        ok(CohorteFolders { folders })
    })
    .await
}

fn offer_sources(app: &AppHandle, project_id: &str) -> Option<Sources> {
    let mut rows = crate::project::folder_rows(app);
    let at = rows.iter().position(|row| row.id == project_id)?;
    let project = rows.remove(at);
    let distro_home = crate::wsl::is_wsl_unc_path(&project.root)
        .then(|| crate::wsl::wsl_home_unc(&project.root))
        .flatten();
    Some(Sources {
        project_id: project.id,
        root: project.root,
        other_roots: rows.iter().map(|row| row.root.clone()).collect(),
        other_dirs: rows.into_iter().filter_map(|row| row.cohorte_dir).collect(),
        home: dirs::home_dir(),
        distro_home: distro_home.map(Into::into),
        accounts: crate::account::claude_folders(app)
            .into_iter()
            .map(|(_, folder)| folder)
            .collect(),
        cohorte_dir: project.cohorte_dir,
    })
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
    let tools = sync::Tools {
        commands: Arc::new(command::command),
        limits: sync::LIMITS,
        acting: state.1.clone(),
    };
    let data = app.path().app_data_dir().ok();
    hub.enable_sync(tools, data.map(|dir| dir.join("cohorte-syncs.json")));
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
            let account_folders: Vec<String> = crate::account::claude_folders(&app)
                .into_iter()
                .filter_map(|(_, folder)| folder)
                .collect();
            let home = dirs::home_dir();
            let all = projects_of(&app);
            let registered = all.iter().map(|p| p.id.clone()).collect();
            let (projects, misplaced) = folder::separate(all, home.as_deref(), &account_folders);
            Plan {
                registered: Some(registered),
                groups: folder::plan(
                    &projects,
                    &crate::account::default_account_id(&app),
                    &|id| account_folder(&app, id),
                ),
                misplaced,
                accounts: candidates(&app),
            }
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
    let Some(state) = app.try_state::<CohorteState>() else {
        return;
    };
    state.2.close();
    if let Some(running) = state.0.get() {
        running.hub.stop_all();
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_started_talk_serializes_to_the_contract_shape() {
        let json = |run_id: Option<&str>| {
            let run_id = run_id.map(String::from);
            serde_json::to_value(StartedTalk { run_id }).unwrap()
        };
        assert_eq!(json(Some("r-1")), serde_json::json!({"runId": "r-1"}));
        assert_eq!(json(None), serde_json::json!({}));
    }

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
                let groups = folder::plan(&[input], "default", &|_| AccountFolder::BuiltIn);
                counted.fetch_add(1, Ordering::SeqCst);
                Plan {
                    groups,
                    ..Plan::default()
                }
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
                let groups = folder::plan(&[input], "default", &|_| AccountFolder::BuiltIn);
                counted.fetch_add(1, Ordering::SeqCst);
                let work = Candidate::new("work", Some("/work".into()), None);
                Plan {
                    groups,
                    accounts: vec![work],
                    ..Plan::default()
                }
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
