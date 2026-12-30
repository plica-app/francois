//! `francois:cohorte:repair` (FR-14 of specs/see-what-there-is-to-decide-in-a-decide-tab.md): lets
//! Cohorte repair the red checks of a pull request. Run by [`super::act`]'s runner, after a fresh
//! detailed read; no text of the ticket goes into its argv.

use super::act::{self, Acting, CohorteAction, Limits, Request};
use super::command::{self, Kind};
use super::decide_detail::{self, CohorteRepair};
use super::read::{self, Commands};
use super::{changes, GroupKey, Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde_json::Value;

struct Repair {
    /// The pull request on screen.
    pr: u64,
}

impl Request for Repair {
    type Read = Value;

    fn read(
        &self,
        found: &Located,
        _project_id: &str,
        id: &str,
        commands: Commands,
    ) -> Result<Value, AppError> {
        changes::detail_answer(found, id, commands, changes::MORE_TIMEOUT)?.ok_or_else(|| {
            AppError::new(
                ErrorCode::CohorteReadFailed,
                "Cohorte's answer is unreadable",
            )
        })
    }

    fn args(&self, answer: &Value, _id: &str, found: &Located) -> Option<Vec<String>> {
        let red = decide_detail::red(answer)?;
        if red.repair != CohorteRepair::Start || red.pr != self.pr {
            return None;
        }
        Some(args(
            found.feature_id.as_deref()?,
            &read::root_argument(found),
        ))
    }

    fn command(
        &self,
        commands: Commands,
        key: &GroupKey,
        args: &[String],
    ) -> Result<CommandBuilder, AppError> {
        Ok(commands(Kind::Action, key, args))
    }

    /// Read as a take's.
    fn answer(&self, out: &[u8]) -> Result<(), AppError> {
        act::answer(CohorteAction::Take, out)
    }
}

fn args(feature: &str, root: &str) -> Vec<String> {
    [
        "autopilot",
        feature,
        "--detach",
        "--json",
        "--no-interactive",
        "--project",
        root,
    ]
    .map(String::from)
    .to_vec()
}

/// Blocks until Cohorte has answered.
pub(super) fn repair(
    hub: &Hub,
    acting: &Acting,
    ticket: (&str, &str),
    pr: u64,
) -> Result<(), AppError> {
    repair_with(hub, acting, ticket, pr, &command::command, act::LIMITS)
}

fn repair_with(
    hub: &Hub,
    acting: &Acting,
    ticket: (&str, &str),
    pr: u64,
    commands: Commands,
    limits: Limits,
) -> Result<(), AppError> {
    act::act_with(hub, acting, ticket, Repair { pr }, commands, limits)
}

#[cfg(test)]
#[path = "repair_tests.rs"]
mod tests;
