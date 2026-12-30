//! `francois:cohorte:answerQuestion`
//! (specs/answer-a-question-or-a-permission-request-with-a.md): one request of a stage, answered
//! whole. Run by [`super::act`]'s runner; the words are never logged, kept or put in an error.

use super::act::{self, Acting, Limits, Request};
use super::answer::{self, Start};
use super::command;
use super::detail::CohorteTicketDetail;
use super::question::{CohorteStageRequest, Raw, MAX_OPTIONS, MAX_QUESTIONS};
use super::read::{self, Commands};
use super::{GroupKey, Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

const GONE: &str =
    "This question was answered elsewhere, or its stage has ended. Nothing was sent.";
const UNFIT: &str = "The answers do not fit the questions.";
const EMPTY: &str = "An answer is empty.";
const TOO_LONG: &str = "The text is too long.";

/// The answer to one question.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct CohorteQuestionAnswer {
    /// Indexes in the question's options.
    pub chosen: Vec<usize>,
    #[serde(default)]
    pub words: Option<String>,
}

struct Answering<'a> {
    request: &'a str,
    answers: &'a [CohorteQuestionAnswer],
    start: Start<'a>,
}

impl Answering<'_> {
    /// SEC-2: the request on screen, when this read still has it and takes it from here.
    fn waiting<'d>(&self, detail: &'d CohorteTicketDetail) -> Option<&'d CohorteStageRequest> {
        let request = detail.ask.as_ref()?.request.as_ref()?;
        (request.answerable && request.id == self.request).then_some(request)
    }
}

impl Request for Answering<'_> {
    /// FR-6: both reads again. A second one that fails says nothing about the request.
    fn read(
        &self,
        found: &Located,
        project_id: &str,
        id: &str,
        commands: Commands,
    ) -> Result<CohorteTicketDetail, AppError> {
        let mut detail =
            read::read_found(found, project_id, id, commands).map_err(|_| act::unread())?;
        let wanted = Some(self.request);
        read::read_request(found, id, &mut detail, wanted, commands, read::TIMEOUT)
            .map_err(|_| act::unread())?;
        Ok(detail)
    }

    fn check(&self, detail: &CohorteTicketDetail) -> Result<(), AppError> {
        match self.waiting(detail) {
            Some(request) if !fits(request, self.answers) => Err(invalid(UNFIT)),
            _ => Ok(()),
        }
    }

    fn gone(&self) -> &'static str {
        GONE
    }

    /// FR-7 and FR-8.
    fn args(&self, detail: &CohorteTicketDetail, id: &str, found: &Located) -> Option<Vec<String>> {
        let request = self.waiting(detail)?;
        let answers = composed(&request.raw, self.answers);
        let root = read::root_argument(found);
        let args = [
            "ticket",
            "answer",
            id,
            "--to",
            &request.id,
            "--answers",
            &answers,
            "--json",
            "--no-interactive",
            "--project",
            &root,
        ];
        Some(args.map(String::from).to_vec())
    }

    fn command(
        &self,
        _commands: Commands,
        key: &GroupKey,
        args: &[String],
    ) -> Result<CommandBuilder, AppError> {
        (self.start)(key, args).ok_or_else(|| act::failed(answer::NOT_UNCHANGED))
    }

    /// FR-9.
    fn answer(&self, out: &[u8]) -> Result<(), AppError> {
        let unconfirmed = || act::failed(act::UNCONFIRMED);
        let value: Value = serde_json::from_slice(out).map_err(|_| unconfirmed())?;
        if let Some(refused) = act::refusal(&value, act::UNCONFIRMED) {
            return Err(refused);
        }
        (act::is_schema(&value, "cohorte.ticket-answer/")
            && value["answered"].as_str() == Some(self.request))
        .then_some(())
        .ok_or_else(unconfirmed)
    }
}

fn invalid(why: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, why)
}

/// What is wrong with the answers whatever is asked. Never repeats the words.
fn problem(answers: &[CohorteQuestionAnswer]) -> Option<&'static str> {
    if answers.is_empty() || answers.len() > MAX_QUESTIONS {
        return Some(UNFIT);
    }
    let mut total = 0;
    for answer in answers {
        if answer.chosen.is_empty() && answer.words.is_none() {
            return Some(EMPTY);
        }
        let mut seen = HashSet::new();
        if !answer
            .chosen
            .iter()
            .all(|&i| i < MAX_OPTIONS && seen.insert(i))
        {
            return Some(UNFIT);
        }
        if let Some(words) = &answer.words {
            if let Some(why) = answer::words_problem(words) {
                return Some(why);
            }
            total += words.encode_utf16().count();
        }
    }
    (total > answer::WORDS_MAX).then_some(TOO_LONG)
}

/// One answer per question, each choice one of its own, and one answer only where one is taken.
fn fits(request: &CohorteStageRequest, answers: &[CohorteQuestionAnswer]) -> bool {
    answers.len() == request.questions.len()
        && request.questions.iter().zip(answers).all(|(q, a)| {
            a.chosen.iter().all(|&i| i < q.options.len())
                && (q.multi_select || a.chosen.len() + usize::from(a.words.is_some()) <= 1)
        })
}

/// FR-8: each question as published, and its one text.
fn composed(questions: &[Raw], answers: &[CohorteQuestionAnswer]) -> String {
    let entries = questions.iter().zip(answers).map(|(question, answer)| {
        let mut chosen = answer.chosen.clone();
        chosen.sort_unstable();
        let text = chosen
            .iter()
            .filter_map(|&i| question.labels.get(i).map(String::as_str))
            .chain(answer.words.as_deref())
            .collect::<Vec<_>>()
            .join(", ");
        (question.question.clone(), Value::String(text))
    });
    Value::Object(entries.collect()).to_string()
}

/// `francois:cohorte:answerQuestion`. Blocks until Cohorte has answered.
pub(super) fn answer_question(
    hub: &Hub,
    acting: &Acting,
    ticket: (&str, &str),
    request: &str,
    answers: &[CohorteQuestionAnswer],
) -> Result<(), AppError> {
    let request = Answering {
        request,
        answers,
        start: &command::words_command,
    };
    send(hub, acting, ticket, request, &command::command, act::LIMITS)
}

/// The answers are checked before anything is read or run.
fn send(
    hub: &Hub,
    acting: &Acting,
    ticket: (&str, &str),
    request: Answering,
    commands: Commands,
    limits: Limits,
) -> Result<(), AppError> {
    if let Some(why) = problem(request.answers) {
        return Err(invalid(why));
    }
    act::act_with(hub, acting, ticket, request, commands, limits)
}

#[cfg(test)]
#[path = "answer_question_tests.rs"]
mod tests;
