//! Stopping one subagent for real (FRAN-180, async-agents FR-18).
//!
//! Claude Code takes a `stop_task` control request naming the CLI's own task id
//! (`agent_by_task`). Its `control_response` proves nothing: CLI 2.1.357 answers
//! `success` for an id it has never heard of. The proof is the
//! `task_notification` with `status: "stopped"`, which `agent_tasks` applies to
//! the card. So a stop is sent, then the card is awaited; without that
//! confirmation the caller gets an error and the card keeps saying `running`.

use super::agents::{dismiss_agent, emit_agent_emissions};
use super::*;
use crate::ipc::{AppError, ErrorCode};
use std::time::{Duration, Instant};

/// How long the CLI has to confirm. Measured: 0.1s to 1.3s on a loaded machine.
pub(crate) const STOP_CONFIRM_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_POLL: Duration = Duration::from_millis(25);

/// What stopping this agent takes, decided under the sessions lock.
enum StopPlan {
    /// It is not running: nothing to stop.
    Settled,
    /// A row added from the panel (`agents_dispatch`): no agent runs behind it.
    Dismiss,
    Send {
        control: Arc<dyn TurnControl>,
        task_id: String,
    },
}

fn plan_stop(s: &Session, agent_id: &str) -> Result<StopPlan, AppError> {
    let running = s.agents.get(agent_id).map(|a| a.status == "running");
    match running {
        None => return Err(AppError::new(ErrorCode::AgentNotFound, "no such agent")),
        Some(false) => return Ok(StopPlan::Settled),
        Some(true) => {}
    }
    let task_id = s
        .agent_by_task
        .iter()
        .find(|(_, id)| *id == agent_id)
        .map(|(task_id, _)| task_id.clone());
    let Some(task_id) = task_id else {
        if s.agent_by_tool.values().any(|id| id == agent_id) {
            return Err(AppError::new(
                ErrorCode::SessionNotRunning,
                "it has not started yet, try again in a moment",
            ));
        }
        return Ok(StopPlan::Dismiss);
    };
    let control = s.current.clone().ok_or_else(no_live_process)?;
    Ok(StopPlan::Send { control, task_id })
}

fn no_live_process() -> AppError {
    AppError::new(
        ErrorCode::SessionNotRunning,
        "the session has no live process to receive the stop",
    )
}

/// Stop a subagent whose lifecycle Francois tracks from the stream. Blocks
/// until the card settles or `timeout` passes. `Ok` ⇔ it no longer runs.
pub(crate) fn stop_tracked_agent(
    env: &dyn SessionEnv,
    session_id: &str,
    agent_id: &str,
    timeout: Duration,
) -> Result<(), AppError> {
    let engine = env.engine();
    let plan = engine
        .with_session(session_id, |s| plan_stop(s, agent_id))
        .ok_or_else(|| AppError::new(ErrorCode::SessionNotFound, "no such session"))??;
    let (control, task_id) = match plan {
        StopPlan::Settled => return Ok(()),
        StopPlan::Dismiss => {
            let ems = engine
                .with_session_mut(session_id, |s| dismiss_agent(s, agent_id, now_ms()))
                .unwrap_or_default();
            emit_agent_emissions(env, session_id, ems);
            return Ok(());
        }
        StopPlan::Send { control, task_id } => (control, task_id),
    };
    // Outside the sessions lock: a blocking pipe write.
    match control.stop_task(&task_id) {
        ControlAck::Applied | ControlAck::AwaitingConfirmation => {}
        ControlAck::Unsupported => {
            return Err(AppError::new(
                ErrorCode::RuntimeUnsupported,
                "this agent cannot stop a single subagent",
            ))
        }
        _ => return Err(no_live_process()),
    }
    let deadline = Instant::now() + timeout;
    loop {
        let running = engine
            .with_session(session_id, |s| {
                s.agents
                    .get(agent_id)
                    .is_some_and(|a| a.status == "running")
            })
            .unwrap_or(false);
        if !running {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Claude Code did not confirm the stop, so it may still be running",
            ));
        }
        std::thread::sleep(STOP_POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::testenv::TestEnv;
    use crate::session::testutil::*;

    fn env_with(s: Session) -> TestEnv {
        TestEnv {
            engine: test_engine_with(s),
            ..Default::default()
        }
    }
    fn stop(env: &TestEnv) -> Result<(), AppError> {
        stop_tracked_agent(env, "s1", "a1", Duration::from_millis(60))
    }
    fn status(env: &TestEnv) -> String {
        env.engine
            .with_session("s1", |s| s.agents["a1"].status.clone())
            .unwrap()
    }

    #[test]
    fn an_agent_without_a_task_id_is_not_claimed_stopped() {
        let mut s = test_session();
        mint_agent(&mut s, "a1", "explorer", "toolu_1", true);
        let env = env_with(s);
        assert_eq!(stop(&env).unwrap_err().code, ErrorCode::SessionNotRunning);
        assert_eq!(status(&env), "running");
    }

    #[test]
    fn without_a_live_process_the_stop_fails_and_the_card_is_unchanged() {
        let mut s = test_session();
        mint_agent(&mut s, "a1", "explorer", "toolu_1", true);
        s.agent_by_task.insert("task-1".into(), "a1".into());
        let env = env_with(s);
        assert_eq!(stop(&env).unwrap_err().code, ErrorCode::SessionNotRunning);
        assert_eq!(status(&env), "running");
    }

    #[test]
    fn a_runtime_that_cannot_stop_one_task_says_so() {
        let mut s = test_session();
        mint_agent(&mut s, "a1", "explorer", "toolu_1", true);
        s.agent_by_task.insert("task-1".into(), "a1".into());
        s.current = Some(FakeTurnControl::new(0, 0));
        let env = env_with(s);
        assert_eq!(stop(&env).unwrap_err().code, ErrorCode::RuntimeUnsupported);
        assert_eq!(status(&env), "running");
    }

    #[test]
    fn a_panel_row_with_nothing_behind_it_is_dismissed_and_a_settled_one_left_alone() {
        let mut s = test_session();
        s.insert_agent(agent_fixture("a1", "explorer", false));
        let env = env_with(s);
        stop(&env).unwrap();
        assert_eq!(status(&env), "error");
        let events = env.session_events.lock().unwrap().len();
        assert!(events > 0);
        stop(&env).unwrap();
        assert_eq!(env.session_events.lock().unwrap().len(), events);
    }
}
