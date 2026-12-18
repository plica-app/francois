//! The desk on the real machine, the event the card follows, and the card's three Tauri
//! commands. Start and Refuse are **only** here — no pipe verb reaches them.

use super::card::{self, HeadInfo, Labels};
use super::desk::{Desk, FailCode, Limits, MissionEnv, OfferSeed, Prepared, SessionPhase};
use super::fingerprint::fingerprint;
use crate::ipc::{AppError, ErrorCode, IpcResult};
use crate::jira::mission_read::MissionTicket;
use crate::session::remote_origin::brief::{compose_untrusted, RemoteTicket};
use crate::session::remote_origin::launch::{self, LocalPlan};
use crate::session::remote_origin::{git, settings, Refusal};
use crate::session::AgentRuntime;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

/// `francois:mission:event` — `{ type: 'changed' }`; the card reads `mission_current` again.
pub const EVENT_CHANNEL: &str = "francois://mission/event";

/// Managed state: the one desk of this app.
pub struct MissionState(pub(crate) Arc<Desk>);

/// What the launch needs from the card's resolution, kept with the offer.
struct LaunchData {
    ticket: crate::jira::TicketRef,
    local: LocalPlan,
    brief: String,
}

struct AppEnv(AppHandle);

/// `launch::start`'s refusal → the spec's failure code. **Choice**: anything the plan check
/// refuses (`changed`, HEAD moved, branch created since) is `changed`; git's own failure is
/// `worktree`; a tool or OS the policy refuses is `unsupported`; a session that could not be
/// created or briefed is `launch`; the rest `francois`.
fn fail_code(e: &AppError) -> FailCode {
    if e.code != ErrorCode::RemoteOriginRefused {
        return FailCode::Launch;
    }
    let reason = e
        .detail
        .as_ref()
        .and_then(|d| d.get("reason"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    match reason {
        r if r == Refusal::Changed.as_str()
            || r == Refusal::Head.as_str()
            || r == Refusal::BranchExists.as_str() =>
        {
            FailCode::Changed
        }
        r if r == Refusal::Git.as_str() => FailCode::Worktree,
        r if r == Refusal::Unsupported.as_str() => FailCode::Unsupported,
        _ => FailCode::Francois,
    }
}

fn remote_ticket(t: &MissionTicket) -> RemoteTicket {
    RemoteTicket {
        key: t.ticket.key.clone(),
        url: t.ticket.url.clone(),
        summary: t.ticket.summary.clone(),
        description: t.description.clone(),
        criteria: t.criteria.clone(),
        reporter: t.reporter.clone(),
        updated_at: t.updated_at,
        comments: t.comments.clone(),
    }
}

impl AppEnv {
    fn build(&self, seed: &OfferSeed) -> Result<Prepared, String> {
        let app = &self.0;
        let local = launch::resolve(app, &seed.project_id, seed.tool, &seed.ticket)
            .map_err(|e| e.message)?;
        let ticket = crate::jira::mission_ticket(
            app,
            &seed.ticket,
            &seed.project_id,
            local.include_jira_comments,
        )
        .map_err(|e| {
            format!(
                "Francois could not read this ticket with its own Jira account: {}",
                e.message
            )
        })?;
        // One fence token per offer: the brief whose hash the card holds is the one launched.
        let brief = compose_untrusted(
            &remote_ticket(&ticket),
            local.include_jira_comments,
            &crate::session::uuid(),
        );
        let head = git::NeutralGit::open(&local.folder)
            .and_then(|g| g.commit_summary(&local.head))
            .map(|(author, date, subject)| HeadInfo {
                author,
                date,
                subject,
            })
            .unwrap_or_default();
        let labels = Labels {
            project_name: crate::project::name_and_root(app, &seed.project_id)
                .map(|(n, _)| n)
                .unwrap_or_default(),
            account_label: crate::account::label_of(app, &local.account),
        };
        let plan = card::plan(seed, &local, &brief);
        let card = card::card(seed, &local, &ticket, &head, &labels);
        Ok(Prepared {
            fingerprint: fingerprint(&plan),
            card,
            launch: Arc::new(LaunchData {
                ticket: ticket.ticket,
                local,
                brief,
            }),
        })
    }
}

impl MissionEnv for AppEnv {
    fn now_ms(&self) -> u64 {
        crate::session::now_ms()
    }
    fn enabled(&self) -> bool {
        settings::load(&self.0).missions
    }
    fn project_at(&self, cwd: &str) -> Option<String> {
        crate::project::project_roots(&self.0)
            .into_iter()
            .find(|(_, root)| crate::project::same_root(root, cwd))
            .map(|(id, _)| id)
    }
    fn provider_ready(&self, tool: AgentRuntime, project_id: &str) -> Result<(), AppError> {
        launch::check_tool(tool)?;
        let seed = crate::project::session_seed(&self.0, project_id).unwrap_or_default();
        launch::pick_account(
            seed.account_id.as_deref(),
            &crate::account::default_account_id(&self.0),
            &launch::known_accounts(&self.0),
            tool,
        )
        .map(|_| ())
        .ok_or_else(|| Refusal::Unsupported.error("no account of this tool on this machine"))
    }
    fn prepare(&self, offer: &OfferSeed) -> Result<Prepared, String> {
        self.build(offer)
    }
    fn launch(&self, offer: &OfferSeed, prepared: &Prepared) -> Result<String, (FailCode, String)> {
        let lost = || (FailCode::Francois, "the offer's plan was lost".to_string());
        let data = prepared
            .launch
            .downcast_ref::<LaunchData>()
            .ok_or_else(lost)?;
        let engine = self.0.state::<crate::session::Engine>();
        let session = launch::start(
            &self.0,
            &engine,
            offer.tool,
            &data.ticket,
            &data.local,
            &data.brief,
        )
        .map_err(|e| (fail_code(&e), e.message))?;
        session
            .get("id")
            .and_then(Value::as_str)
            .map(String::from)
            .ok_or_else(lost)
    }
    fn session_phase(&self, session_id: &str) -> SessionPhase {
        let engine = self.0.state::<crate::session::Engine>();
        match engine.cli_session_state(session_id, &self.0) {
            None => SessionPhase::Gone,
            Some(s) if s.settled && !s.waiting_on_user => SessionPhase::Settled,
            Some(_) => SessionPhase::Busy,
        }
    }
    fn changed(&self) {
        let _ = self.0.emit(EVENT_CHANNEL, json!({ "type": "changed" }));
    }
    fn limits(&self) -> Limits {
        let s = settings::load(&self.0);
        Limits::lowered(s.cards_per_hour, s.refusals_before_lockout)
    }
    fn lock_out(&self) -> bool {
        settings::turn_missions_off(&self.0)
    }
    fn load_counters(&self) -> Result<super::counters::Counters, ()> {
        let dir = self.0.path().app_data_dir().map_err(|_| ())?;
        super::counters::load_from(&dir)
    }
    fn save_counters(&self, c: &super::counters::Counters) {
        if let Ok(dir) = self.0.path().app_data_dir() {
            let _ = super::counters::save_in(&dir, c);
        }
    }
}

/// `main.rs`'s `.setup()`: put the desk in place before the CLI server can take an offer.
pub fn install(app: &AppHandle) {
    let env: Arc<dyn MissionEnv> = Arc::new(AppEnv(app.clone()));
    app.manage(MissionState(Arc::new(Desk::new(env))));
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MissionAcceptInput {
    pub offer_id: String,
    pub fingerprint: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MissionDeclineInput {
    pub offer_id: String,
}

/// francois:mission:current — the card of the offer waiting for the person, or `null`.
#[tauri::command(async)]
pub fn mission_current(state: State<'_, MissionState>) -> IpcResult<Option<Value>> {
    crate::ipc::ok(state.0.current())
}

/// francois:mission:accept — the card's Start. Launches off this thread; the card follows the
/// offer through the event.
#[tauri::command(async)]
pub fn mission_accept(state: State<'_, MissionState>, input: MissionAcceptInput) -> IpcResult<()> {
    let desk = state.0.clone();
    if let Err(e) = desk.accept(&input.offer_id, &input.fingerprint) {
        return e.into();
    }
    let id = input.offer_id;
    let _ = std::thread::Builder::new()
        .name("mission-launch".into())
        .spawn(move || desk.launch(&id));
    crate::ipc::ok(())
}

/// francois:mission:dismiss — close the card of an offer already started (or failed).
#[tauri::command(async)]
pub fn mission_dismiss(
    state: State<'_, MissionState>,
    input: MissionDeclineInput,
) -> IpcResult<()> {
    state.0.dismiss(&input.offer_id).into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MissionShownInput {
    pub offer_id: String,
    pub visible: bool,
}

/// francois:mission:shown — the webview says the card is visible on screen (or hidden again).
/// Start's 2-second delay counts from here (PLIC-31 F7), never from when the card was built.
#[tauri::command(async)]
pub fn mission_shown(state: State<'_, MissionState>, input: MissionShownInput) -> IpcResult<()> {
    state.0.shown(&input.offer_id, input.visible).into()
}

/// francois:mission:decline — the card's Refuse.
#[tauri::command(async)]
pub fn mission_decline(
    state: State<'_, MissionState>,
    input: MissionDeclineInput,
) -> IpcResult<()> {
    state.0.decline(&input.offer_id).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_refusals_map_onto_the_specs_codes_only() {
        assert_eq!(fail_code(&Refusal::Changed.error("x")), FailCode::Changed);
        assert_eq!(fail_code(&Refusal::Head.error("x")), FailCode::Changed);
        assert_eq!(
            fail_code(&Refusal::BranchExists.error("x")),
            FailCode::Changed
        );
        assert_eq!(fail_code(&Refusal::Git.error("x")), FailCode::Worktree);
        assert_eq!(
            fail_code(&Refusal::Unsupported.error("x")),
            FailCode::Unsupported
        );
        assert_eq!(fail_code(&Refusal::Mode.error("x")), FailCode::Francois);
        assert_eq!(
            fail_code(&AppError::new(ErrorCode::Internal, "x")),
            FailCode::Launch
        );
    }
}
