//! FR-4..FR-7: where a ticket stands, step by step. Pure: it reads only what one answer published.

use super::detail::{CohorteFlowLine, CohorteLineId, CohorteLineState};
use super::lane::{classify, Facts};
use super::{CohorteAsk, CohorteLane};

use CohorteLineId as LineId;
use CohorteLineState as LineState;

/// One entry of `stages`, already sanitized.
#[derive(Clone, Debug, Default)]
pub(super) struct Run {
    pub(super) stage: String,
    pub(super) status: Option<String>,
    pub(super) model: Option<String>,
    pub(super) verdict: Option<String>,
    pub(super) round: Option<u32>,
    pub(super) started_at: Option<u64>,
    pub(super) ended_at: Option<u64>,
    pub(super) cost: Option<f64>,
    pub(super) note: Option<String>,
}

/// The published approval of checkpoint 1.
#[derive(Clone, Debug, Default)]
pub(super) struct Approval {
    pub(super) at: Option<u64>,
    pub(super) rationale: Option<String>,
}

/// What one answer says about where the ticket has been.
#[derive(Default)]
pub(super) struct Published<'a> {
    pub(super) phase: Option<&'a str>,
    pub(super) status: Option<&'a str>,
    pub(super) has_feature: bool,
    pub(super) has_plan: bool,
    pub(super) has_pr: bool,
    pub(super) merged: bool,
    pub(super) approval: Option<Approval>,
    pub(super) runs: Vec<Run>,
    pub(super) rounds: Option<u32>,
}

fn step_of(stage: &str) -> Option<LineId> {
    match stage {
        "build" => Some(LineId::Build),
        "review" | "fix" | "sync" => Some(LineId::Review),
        "verify" => Some(LineId::Verify),
        "ship" => Some(LineId::Ship),
        "learn" | "reconcile" => Some(LineId::Merge),
        _ => None,
    }
}

fn last_step(published: &Published) -> Option<LineId> {
    published.runs.last().and_then(|run| step_of(&run.stage))
}

/// FR-4: the line in hand.
pub(super) fn current(published: &Published) -> Option<LineId> {
    let Some(phase) = published.phase else {
        return match published.status? {
            "discussion" | "validate" | "rejected" => Some(LineId::Ticket),
            "backlog" | "framing" => Some(LineId::Plan),
            "pr" => Some(LineId::Merge),
            _ => None,
        };
    };
    match phase {
        "provisioning" | "framing" | "freezing" => Some(LineId::Plan),
        "cp1" => Some(LineId::Checkpoint1),
        "autopilot" if published.runs.is_empty() => Some(LineId::Build),
        "autopilot" | "failed" => last_step(published),
        "cp2" => Some(LineId::Checkpoint2),
        "cp3" | "shipping" => Some(LineId::Ship),
        "pr" | "merging" | "closing" => Some(LineId::Merge),
        _ => None,
    }
}

/// FR-5: the state of the line in hand, from the same table as the list's lane.
pub(super) fn state_in_hand(facts: &Facts) -> LineState {
    let at = facts.phase.or(facts.status);
    match classify(facts) {
        Some((CohorteLane::NeedsYou, Some(CohorteAsk::Failed | CohorteAsk::Lost))) => {
            LineState::Failed
        }
        Some((CohorteLane::NeedsYou, _)) => LineState::Waiting,
        Some((CohorteLane::Running, _)) => LineState::Running,
        Some((CohorteLane::Unknown, _)) | None => LineState::Unknown,
        _ if at == Some("rejected") => LineState::Failed,
        _ if at == Some("pr") => LineState::Waiting,
        Some((CohorteLane::Backlog, _)) => LineState::Todo,
        _ => LineState::Unknown,
    }
}

/// The lines of this ticket, in order: the seven steps and the checkpoints with something to show.
fn order(published: &Published, current: Option<LineId>) -> Vec<LineId> {
    let mut lines = vec![LineId::Ticket, LineId::Plan];
    if current == Some(LineId::Checkpoint1) || published.approval.is_some() {
        lines.push(LineId::Checkpoint1);
    }
    // FR-7: with no stage to follow, checkpoint 2 sits just before *build*.
    let before_build = lines.len();
    lines.extend([
        LineId::Build,
        LineId::Review,
        LineId::Verify,
        LineId::Ship,
        LineId::Merge,
    ]);
    if current == Some(LineId::Checkpoint2) {
        let at = last_step(published)
            .and_then(|step| lines.iter().position(|id| *id == step))
            .map_or(before_build, |index| index + 1);
        lines.insert(at, LineId::Checkpoint2);
    }
    lines
}

/// FR-6: what proves a step happened.
fn traced(published: &Published, id: LineId) -> bool {
    let last_run_done = || {
        published
            .runs
            .iter()
            .rev()
            .find(|run| step_of(&run.stage) == Some(id))
            .is_some_and(|run| run.status.as_deref() == Some("done"))
    };
    match id {
        LineId::Ticket => {
            published.has_feature
                || published
                    .status
                    .is_some_and(|s| !matches!(s, "discussion" | "validate" | "rejected"))
        }
        LineId::Plan => published.has_plan,
        LineId::Checkpoint1 => published.approval.is_some(),
        LineId::Checkpoint2 => false,
        LineId::Build | LineId::Review | LineId::Verify => last_run_done(),
        LineId::Ship => published.has_pr || last_run_done(),
        LineId::Merge => published.merged,
    }
}

/// FR-6, with checkpoint 2 open: the last stage did not finish, or was not told to ship.
fn refused(published: &Published) -> Option<LineId> {
    let run = published.runs.last()?;
    let unfinished = run.status.as_deref() != Some("done");
    let held = run.verdict.as_deref().is_some_and(|v| v != "SHIP");
    step_of(&run.stage).filter(|_| unfinished || held)
}

fn line(published: &Published, id: LineId, state: LineState) -> CohorteFlowLine {
    let mut line = CohorteFlowLine::new(id, state);
    if id == LineId::Checkpoint1 {
        if let Some(approval) = published
            .approval
            .as_ref()
            .filter(|_| state == LineState::Done)
        {
            line.ended_at = approval.at;
            line.note = approval.rationale.clone();
        }
        return line;
    }
    let runs: Vec<&Run> = published
        .runs
        .iter()
        .filter(|run| step_of(&run.stage) == Some(id))
        .collect();
    let Some(last) = runs.last() else {
        return line;
    };
    line.model = last.model.clone();
    line.started_at = last.started_at;
    line.ended_at = last.ended_at;
    line.note = last.note.clone();
    line.duration_ms = runs
        .iter()
        .filter_map(|run| Some(run.ended_at?.saturating_sub(run.started_at?)))
        .reduce(u64::saturating_add);
    line.cost_usd = runs.iter().filter_map(|run| run.cost).reduce(|a, b| a + b);
    if id == LineId::Review {
        // A fix run carries no verdict: the last one given stands.
        line.verdict = runs.iter().rev().find_map(|run| run.verdict.clone());
        line.round = last.round.or(published.rounds).filter(|round| *round > 0);
    }
    line
}

/// FR-6, FR-7. `in_hand` is the state of the line [`current`] names.
pub(super) fn flow(published: &Published, in_hand: Option<LineState>) -> Vec<CohorteFlowLine> {
    let current = current(published);
    let lines = order(published, current);
    let position = current.and_then(|id| lines.iter().position(|line| *line == id));
    let refused = refused(published).filter(|_| current == Some(LineId::Checkpoint2));
    lines
        .iter()
        .enumerate()
        .map(|(index, &id)| {
            let state = match position {
                Some(at) if index == at => in_hand.unwrap_or(LineState::Unknown),
                Some(at) if index > at => LineState::Todo,
                _ if refused == Some(id) => LineState::Failed,
                _ if traced(published, id) => LineState::Done,
                _ => LineState::Unknown,
            };
            line(published, id, state)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use CohorteLineId as Id;
    use CohorteLineState as State;

    fn run(stage: &str, status: &str) -> Run {
        Run {
            stage: stage.into(),
            status: Some(status.into()),
            ..Run::default()
        }
    }

    fn published<'a>(phase: Option<&'a str>, status: Option<&'a str>) -> Published<'a> {
        Published {
            phase,
            status,
            has_feature: phase.is_some(),
            ..Published::default()
        }
    }

    fn phase(p: &str) -> Published<'_> {
        published(Some(p), Some("building"))
    }

    fn state_of(lines: &[CohorteFlowLine], id: Id) -> State {
        lines.iter().find(|l| l.id == id).expect("a line").state
    }

    fn ids(lines: &[CohorteFlowLine]) -> Vec<Id> {
        lines.iter().map(|l| l.id).collect()
    }

    #[test]
    fn a_ticket_with_no_feature_is_placed_by_its_status() {
        for (status, expected) in [
            ("discussion", Some(Id::Ticket)),
            ("validate", Some(Id::Ticket)),
            ("rejected", Some(Id::Ticket)),
            ("backlog", Some(Id::Plan)),
            ("framing", Some(Id::Plan)),
            ("pr", Some(Id::Merge)),
            ("done", None),
            ("abandoned", None),
            ("building", None),
            ("parked", None),
        ] {
            assert_eq!(
                current(&published(None, Some(status))),
                expected,
                "{status}"
            );
        }
    }

    #[test]
    fn a_feature_is_placed_by_its_phase() {
        for (name, expected) in [
            ("provisioning", Some(Id::Plan)),
            ("framing", Some(Id::Plan)),
            ("freezing", Some(Id::Plan)),
            ("cp1", Some(Id::Checkpoint1)),
            ("autopilot", Some(Id::Build)),
            ("cp2", Some(Id::Checkpoint2)),
            ("failed", None),
            ("cp3", Some(Id::Ship)),
            ("shipping", Some(Id::Ship)),
            ("pr", Some(Id::Merge)),
            ("merging", Some(Id::Merge)),
            ("closing", Some(Id::Merge)),
            ("done", None),
            ("abandoned", None),
            ("acceptance", None),
        ] {
            assert_eq!(current(&phase(name)), expected, "{name}");
        }
    }

    #[test]
    fn autopilot_and_failed_follow_the_last_stage() {
        for (stage, step) in [
            ("build", Some(Id::Build)),
            ("review", Some(Id::Review)),
            ("fix", Some(Id::Review)),
            ("sync", Some(Id::Review)),
            ("verify", Some(Id::Verify)),
            ("ship", Some(Id::Ship)),
            ("learn", Some(Id::Merge)),
            ("reconcile", Some(Id::Merge)),
            ("mystery", None),
        ] {
            for name in ["autopilot", "failed"] {
                let mut p = phase(name);
                p.runs = vec![run("build", "done"), run(stage, "running")];
                assert_eq!(current(&p), step, "{name} {stage}");
            }
        }
    }

    #[test]
    fn the_seven_steps_are_always_there_in_order() {
        let lines = flow(&published(None, Some("backlog")), Some(State::Todo));
        assert_eq!(
            ids(&lines),
            [
                Id::Ticket,
                Id::Plan,
                Id::Build,
                Id::Review,
                Id::Verify,
                Id::Ship,
                Id::Merge
            ]
        );
        assert_eq!(state_of(&lines, Id::Ticket), State::Done);
        assert_eq!(state_of(&lines, Id::Plan), State::Todo);
        assert!(lines[2..].iter().all(|l| l.state == State::Todo));
    }

    #[test]
    fn a_step_before_the_line_in_hand_is_done_only_with_a_trace() {
        let mut p = phase("cp3");
        let lines = flow(&p, Some(State::Waiting));
        for id in [Id::Plan, Id::Build, Id::Review, Id::Verify] {
            assert_eq!(state_of(&lines, id), State::Unknown, "{id:?}");
        }
        assert_eq!(state_of(&lines, Id::Ticket), State::Done);
        assert_eq!(state_of(&lines, Id::Ship), State::Waiting);
        assert_eq!(state_of(&lines, Id::Merge), State::Todo);

        p.has_plan = true;
        p.runs = vec![
            run("build", "done"),
            run("review", "done"),
            run("verify", "done"),
        ];
        let lines = flow(&p, Some(State::Waiting));
        for id in [Id::Plan, Id::Build, Id::Review, Id::Verify] {
            assert_eq!(state_of(&lines, id), State::Done, "{id:?}");
        }
        // The last run of a step is the one that counts.
        p.runs.push(run("build", "stopped"));
        assert_eq!(
            state_of(&flow(&p, Some(State::Waiting)), Id::Build),
            State::Unknown
        );
    }

    #[test]
    fn with_no_line_in_hand_only_traces_say_done() {
        let mut p = phase("done");
        let lines = flow(&p, None);
        for id in [Id::Plan, Id::Build, Id::Ship, Id::Merge] {
            assert_eq!(state_of(&lines, id), State::Unknown, "{id:?}");
        }
        p.has_pr = true;
        p.merged = true;
        let lines = flow(&p, None);
        assert_eq!(state_of(&lines, Id::Ship), State::Done);
        assert_eq!(state_of(&lines, Id::Merge), State::Done);
        assert_eq!(state_of(&lines, Id::Build), State::Unknown);
    }

    #[test]
    fn the_ticket_step_needs_a_feature_or_a_status_past_validation() {
        let state = |status| state_of(&flow(&published(None, status), None), Id::Ticket);
        for status in ["discussion", "validate", "rejected"] {
            assert_eq!(state(Some(status)), State::Unknown);
        }
        assert_eq!(state(None), State::Unknown);
        assert_eq!(state(Some("done")), State::Done);
        let taken = published(Some("autopilot"), Some("validate"));
        assert_eq!(state_of(&flow(&taken, None), Id::Ticket), State::Done);
    }

    #[test]
    fn checkpoint_1_follows_the_plan_while_open_or_once_approved() {
        let lines = flow(&phase("cp1"), Some(State::Waiting));
        assert_eq!(ids(&lines)[1..3], [Id::Plan, Id::Checkpoint1]);
        assert_eq!(state_of(&lines, Id::Checkpoint1), State::Waiting);
        assert!(!ids(&flow(&phase("autopilot"), Some(State::Running))).contains(&Id::Checkpoint1));

        let mut p = phase("autopilot");
        p.approval = Some(Approval {
            at: Some(5),
            rationale: Some("go".into()),
        });
        let lines = flow(&p, Some(State::Running));
        let cp1 = &lines[2];
        assert_eq!((cp1.id, cp1.state), (Id::Checkpoint1, State::Done));
        assert_eq!((cp1.ended_at, cp1.note.as_deref()), (Some(5), Some("go")));
    }

    #[test]
    fn checkpoint_2_exists_only_while_open_and_follows_the_last_stage() {
        let mut p = phase("cp2");
        p.runs = vec![run("build", "done"), run("review", "done")];
        let lines = flow(&p, Some(State::Waiting));
        assert_eq!(ids(&lines)[3..5], [Id::Review, Id::Checkpoint2]);
        assert_eq!(state_of(&lines, Id::Verify), State::Todo);
        p.runs.clear();
        assert_eq!(
            ids(&flow(&p, Some(State::Waiting)))[1..3],
            [Id::Plan, Id::Checkpoint2]
        );
        p.phase = Some("autopilot");
        assert!(!ids(&flow(&p, Some(State::Running))).contains(&Id::Checkpoint2));
    }

    #[test]
    fn at_checkpoint_2_an_unfinished_or_refused_last_stage_failed() {
        let failed = |last: Run| {
            let mut p = phase("cp2");
            p.runs = vec![run("build", "done"), last];
            state_of(&flow(&p, Some(State::Waiting)), Id::Review)
        };
        assert_eq!(failed(run("fix", "stopped")), State::Failed);
        let mut refused = run("review", "done");
        refused.verdict = Some("REVISE".into());
        assert_eq!(failed(refused.clone()), State::Failed);
        refused.verdict = Some("SHIP".into());
        assert_eq!(failed(refused), State::Done);
        assert_eq!(failed(run("review", "done")), State::Done);
    }

    #[test]
    fn a_step_line_sums_its_runs_and_quotes_the_last() {
        let first = Run {
            model: Some("opus".into()),
            verdict: Some("REVISE".into()),
            started_at: Some(1_000),
            ended_at: Some(3_000),
            cost: Some(0.5),
            ..run("review", "done")
        };
        let last = Run {
            model: Some("sonnet".into()),
            started_at: Some(4_000),
            ended_at: Some(5_000),
            cost: Some(0.25),
            note: Some("fixed".into()),
            ..run("fix", "done")
        };
        let unfinished = Run {
            started_at: Some(6_000),
            ..run("build", "running")
        };
        let mut p = phase("autopilot");
        p.rounds = Some(2);
        p.runs = vec![first, last, unfinished];
        let lines = flow(&p, Some(State::Running));
        let review = lines.iter().find(|l| l.id == Id::Review).unwrap();
        assert_eq!(review.model.as_deref(), Some("sonnet"));
        assert_eq!(review.verdict.as_deref(), Some("REVISE"));
        assert_eq!(review.round, Some(2));
        assert_eq!(review.started_at, Some(4_000));
        assert_eq!(review.ended_at, Some(5_000));
        assert_eq!(review.duration_ms, Some(3_000));
        assert_eq!(review.cost_usd, Some(0.75));
        assert_eq!(review.note.as_deref(), Some("fixed"));
        let build = lines.iter().find(|l| l.id == Id::Build).unwrap();
        assert_eq!((build.duration_ms, build.cost_usd), (None, None));
        assert_eq!((build.verdict.as_ref(), build.round), (None, None));
    }

    #[test]
    fn the_state_of_the_line_in_hand_comes_from_the_lane() {
        let of = |phase: Option<&str>, status: Option<&str>, waits: Vec<&str>, driver| {
            state_in_hand(&crate::cohorte::lane::Facts {
                kind: Some("feature"),
                phase,
                status,
                record: phase.is_some(),
                checkpoint: false,
                waits,
                driver,
                lost: false,
            })
        };
        assert_eq!(of(Some("cp1"), None, vec![], false), State::Waiting);
        assert_eq!(of(Some("failed"), None, vec![], false), State::Failed);
        assert_eq!(of(Some("autopilot"), None, vec![], false), State::Running);
        assert_eq!(
            of(Some("framing"), None, vec!["lead"], true),
            State::Running
        );
        assert_eq!(
            of(Some("framing"), None, vec!["lead"], false),
            State::Waiting
        );
        assert_eq!(of(Some("pr"), None, vec![], false), State::Waiting);
        assert_eq!(of(None, Some("pr"), vec![], false), State::Waiting);
        assert_eq!(of(None, Some("validate"), vec![], false), State::Waiting);
        assert_eq!(of(None, Some("rejected"), vec![], false), State::Failed);
        assert_eq!(of(None, Some("backlog"), vec![], false), State::Todo);
        assert_eq!(of(None, Some("discussion"), vec![], false), State::Todo);
        // No record: in progress in the tracker only.
        assert_eq!(of(None, Some("framing"), vec![], false), State::Todo);
        assert_eq!(of(Some("acceptance"), None, vec![], false), State::Unknown);
    }
}
