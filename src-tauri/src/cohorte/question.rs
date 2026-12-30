//! What a stage asks, read loosely from `ticket show --detail`
//! (FR-2..FR-4 of specs/answer-a-question-or-a-permission-request-with-a.md).

use super::answer::WORDS_MAX;
use super::lane::millis;
use super::lead_ask::{fit, items, line, prose};
use super::read::valid_id;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

const MAX_ID: usize = 200;
const MAX_STAGE: usize = 40;
pub(super) const MAX_QUESTIONS: usize = 20;
const MAX_QUESTION: usize = 4_000;
const MAX_HEADER: usize = 200;
pub(super) const MAX_OPTIONS: usize = 20;
const MAX_LABEL: usize = 300;
const MAX_DESCRIPTION: usize = 2_000;
const RECOMMENDED: &str = "(recommended)";
/// UTF-16 units `--answers` may take: Windows caps a whole command line at 32,767.
const ARGV_BUDGET: usize = 30_000;
/// The most the user's words add to it: a quote is escaped in the JSON, then on the command line.
const WORDS_ALLOWANCE: usize = 4 * WORDS_MAX;

/// One request of a stage.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteStageRequest {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    pub questions: Vec<CohorteStageQuestion>,
    /// It can be answered from here (FR-3).
    pub answerable: bool,
    /// Something was left out or shortened to fit the limits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    /// Cohorte's own texts, in the order of `questions`: what an answer is made of.
    #[serde(skip)]
    pub(super) raw: Vec<Raw>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteStageQuestion {
    pub question: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub multi_select: bool,
    pub options: Vec<CohorteStageOption>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteStageOption {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub recommended: bool,
}

/// One question and its labels as published, before any sanitizing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Raw {
    pub(super) question: String,
    pub(super) labels: Vec<String>,
}

/// The request the page shows (FR-2), or the `wanted` one for an answer to it (FR-6).
/// `None`: no such request of a stage waits, or nothing of it can be read.
pub(super) fn stage_request(value: &Value, wanted: Option<&str>) -> Option<CohorteStageRequest> {
    let waiting = || {
        items(&value["detail"]["questions"]).filter(|e| {
            e.is_object()
                && e["stage"].as_str() != Some("lead")
                && e["kept"].as_bool() != Some(true)
        })
    };
    let here = |e: &&Value| e["answer"].as_str() == Some("here");
    let entry = match wanted {
        Some(id) => waiting().find(|e| e["requestId"].as_str() == Some(id))?,
        None => waiting().find(here).or_else(|| waiting().next())?,
    };

    let mut cut = false;
    let published = items(&entry["questions"]).count();
    let mut read: Vec<_> = items(&entry["questions"])
        .filter_map(|q| question(q, &mut cut))
        .collect();
    // A question with no answer of its own would leave the request half answered.
    cut |= read.len() < published || read.len() > MAX_QUESTIONS;
    read.truncate(MAX_QUESTIONS);
    let (questions, raw): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    if questions.is_empty() {
        return None;
    }

    let id = line(&entry["requestId"], MAX_ID, &mut cut)?;
    // An entry carries no time of its own: the feature's wait has it, when it is for this request.
    let wait = &value["feature"]["waiting"];
    let at = (wait["requestId"] == entry["requestId"])
        .then(|| wait["at"].as_str().and_then(millis))
        .flatten();
    let stage = line(&entry["stage"], MAX_STAGE, &mut cut);
    let mut texts = HashSet::new();
    let answerable = here(&entry)
        && entry["requestId"].as_str().is_some_and(valid_id)
        && !cut
        && fits_argv(&raw)
        && questions.iter().all(|q| texts.insert(q.question.as_str()));
    Some(CohorteStageRequest {
        id,
        stage,
        at,
        answerable,
        cut,
        questions,
        raw,
    })
}

/// Whether every label chosen and the longest words still make a command line that can be run.
fn fits_argv(raw: &[Raw]) -> bool {
    // As JSON, plus a backslash for each quote and backslash of it: at least what quoting adds.
    let cost = |text: &String| {
        let json = Value::from(text.as_str()).to_string();
        json.encode_utf16().count() + json.matches(['"', '\\']).count()
    };
    let published: usize = raw
        .iter()
        .flat_map(|r| std::iter::once(&r.question).chain(&r.labels))
        .map(cost)
        .sum();
    published + WORDS_ALLOWANCE <= ARGV_BUDGET
}

fn question(value: &Value, cut: &mut bool) -> Option<(CohorteStageQuestion, Raw)> {
    let published = value["question"].as_str()?;
    let question = prose(&value["question"], MAX_QUESTION, cut)?;
    let mut read: Vec<_> = items(&value["options"])
        .filter_map(|o| option(o, cut))
        .collect();
    *cut |= read.len() > MAX_OPTIONS;
    read.truncate(MAX_OPTIONS);
    let (options, labels) = read.into_iter().unzip();
    let shown = CohorteStageQuestion {
        question,
        header: line(&value["header"], MAX_HEADER, cut),
        multi_select: value["multiSelect"].as_bool().unwrap_or(false),
        options,
    };
    let raw = Raw {
        question: published.to_string(),
        labels,
    };
    Some((shown, raw))
}

/// A choice to show, and its label as published. One that is skipped is skipped in both.
fn option(value: &Value, cut: &mut bool) -> Option<(CohorteStageOption, String)> {
    let published = value["label"].as_str()?;
    // Uncut: the mark is looked for at the end of the whole label.
    let whole = line(&value["label"], usize::MAX, cut)?;
    let (label, recommended) = unmarked(&whole);
    let option = CohorteStageOption {
        label: fit(label.to_string(), MAX_LABEL, cut)?,
        description: prose(&value["description"], MAX_DESCRIPTION, cut),
        recommended,
    };
    Some((option, published.to_string()))
}

/// FR-4: the label without its `(Recommended)` mark, and whether it had one. A label that is only
/// the mark keeps it.
fn unmarked(label: &str) -> (&str, bool) {
    label
        .len()
        .checked_sub(RECOMMENDED.len())
        .and_then(|at| Some((label.get(..at)?, label.get(at..)?)))
        .filter(|(_, mark)| mark.eq_ignore_ascii_case(RECOMMENDED))
        .map(|(rest, _)| rest.trim_end())
        .filter(|rest| !rest.is_empty())
        .map_or((label, false), |rest| (rest, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DETAIL: &str = include_str!("fixtures/v1.16.0/ticket-detail-question.synthetic.json");

    fn read(entries: Value) -> Option<CohorteStageRequest> {
        stage_request(&json!({"detail": {"questions": entries}}), None)
    }

    fn entry(id: &str, questions: Value) -> Value {
        json!({"requestId": id, "stage": "build", "answer": "here", "questions": questions})
    }

    fn one(questions: Value) -> CohorteStageRequest {
        read(json!([entry("q1", questions)])).expect("a request")
    }

    fn labelled(label: &str) -> (CohorteStageOption, CohorteStageRequest) {
        let request = one(json!([{"question": "a?", "options": [{"label": label}]}]));
        (request.questions[0].options[0].clone(), request)
    }

    #[test]
    fn the_request_serializes_to_the_contract_shape() {
        let request = stage_request(&serde_json::from_str(DETAIL).unwrap(), None).unwrap();
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({
                "id": "q7",
                "stage": "build",
                "at": 1_798_624_271_403_u64,
                "answerable": true,
                "questions": [
                    {
                        "question": "Which store should hold the drafts?",
                        "header": "Store",
                        "multiSelect": false,
                        "options": [
                            {"label": "Memory", "description": "Gone when the app quits.", "recommended": true},
                            {"label": "Disk"}
                        ]
                    },
                    {
                        "question": "Which screens get it?",
                        "multiSelect": true,
                        "options": [{"label": "List"}, {"label": "Page", "recommended": true}, {"label": "Palette"}]
                    }
                ]
            })
        );
        assert_eq!(request.raw[0].labels, ["Memory (Recommended)", "Disk"]);
    }

    #[test]
    fn the_time_is_the_waiting_one_of_the_chosen_request_only() {
        let mut e = entry("q1", json!([{"question": "a?"}]));
        // Cohorte puts no time on an entry: one that is there is not read.
        e["at"] = json!("2026-01-01T00:00:00.000Z");
        let at = "2026-12-30T09:51:11.403Z";
        for (waiting, expected) in [
            (
                json!({"requestId": "q1", "at": at}),
                Some(1_798_624_271_403),
            ),
            (json!({"requestId": "q2", "at": at}), None),
            (json!({"at": at}), None),
            (json!({"requestId": "q1"}), None),
            (json!({"requestId": "q1", "at": "soon"}), None),
            (json!(null), None),
        ] {
            let value = json!({"feature": {"waiting": waiting}, "detail": {"questions": [e]}});
            assert_eq!(
                stage_request(&value, None).unwrap().at,
                expected,
                "{waiting}"
            );
        }
    }

    #[test]
    fn a_real_read_of_cohorte_is_read() {
        let real = include_str!("fixtures/v1.16.0/ticket-detail-question.json");
        let request = stage_request(&serde_json::from_str(real).unwrap(), None).unwrap();
        assert_eq!(request.id, "43e41139-32e0-480b-b0e0-e19963307ad9");
        assert_eq!(request.stage.as_deref(), Some("build"));
        assert_eq!(request.at, Some(1_798_628_694_166));
        assert_eq!((request.answerable, request.cut), (true, false));
        assert_eq!(request.questions.len(), 4);
        for (shown, raw) in request.questions.iter().zip(&request.raw) {
            assert!(shown.header.is_some());
            assert!(!shown.multi_select && shown.options[0].recommended);
            assert_eq!(raw.question, shown.question);
            assert!(raw.labels[0].ends_with(" (Recommended)"));
        }
        assert_eq!(
            request.questions[0].options[0].label,
            "Not confirmed + text"
        );
    }

    #[test]
    fn lead_and_kept_entries_are_left_out_and_here_wins() {
        let q = json!([{"question": "a?"}]);
        let with = |id: &str, stage: &str, answer: &str, kept: Value| json!({"requestId": id, "stage": stage, "answer": answer, "kept": kept, "questions": q});
        let lead = with("q1", "lead", "here", json!(null));
        let kept = with("q2", "build", "here", json!(true));
        let terminal = with("q3", "build", "terminal", json!(false));
        let here = with("q4", "fix", "here", json!(null));
        let id = |entries: Value| read(entries).map(|r| r.id);
        assert_eq!(
            id(json!([lead, kept, terminal, here])).as_deref(),
            Some("q4")
        );
        assert_eq!(id(json!([7, lead, kept, terminal])).as_deref(), Some("q3"));
        assert_eq!(id(json!([lead, kept])), None);
        for nothing in [
            json!(null),
            json!([]),
            json!("no"),
            json!([entry("q1", json!([]))]),
        ] {
            assert_eq!(read(nothing.clone()), None, "{nothing}");
        }
        assert_eq!(stage_request(&json!({}), None), None);
    }

    #[test]
    fn only_the_word_here_and_a_good_id_are_answerable() {
        for (answer, expected) in [
            (json!("here"), true),
            (json!("terminal"), false),
            (json!("run"), false),
            (json!("lead"), false),
            (json!("Here"), false),
            (json!("a-word-of-later"), false),
            (json!(null), false),
        ] {
            let mut e = entry("q1", json!([{"question": "a?"}]));
            e["answer"] = answer.clone();
            assert_eq!(read(json!([e])).unwrap().answerable, expected, "{answer}");
        }
        for id in ["--help", "a b", "a/b", ".q"] {
            let request = read(json!([entry(id, json!([{"question": "a?"}]))])).unwrap();
            assert!(!request.answerable, "{id}");
        }
        for id in [json!(null), json!(""), json!(4)] {
            let mut e = entry("q1", json!([{"question": "a?"}]));
            e["requestId"] = id.clone();
            assert_eq!(read(json!([e])), None, "{id}");
        }
    }

    #[test]
    fn the_recommended_mark_is_read_at_the_end_of_a_label() {
        for label in [
            "Go (Recommended)",
            "Go (recommended)",
            "Go (RECOMMENDED)  ",
            "  Go(Recommended)",
            "Go    (ReCoMmEnDeD)",
        ] {
            let (option, request) = labelled(label);
            assert_eq!(
                (option.label.as_str(), option.recommended),
                ("Go", true),
                "{label:?}"
            );
            assert_eq!(request.raw[0].labels, [label]);
            assert!(request.answerable && !request.cut);
        }
        for label in [
            "Go (Recommended) now",
            "(Recommended) Go",
            "Go recommended",
            "(Recommended)",
            "é",
        ] {
            let (option, _) = labelled(label);
            assert_eq!(
                (option.label.as_str(), option.recommended),
                (label, false),
                "{label:?}"
            );
        }
    }

    #[test]
    fn what_has_another_shape_is_skipped_and_an_index_still_means_the_same() {
        let request = one(json!([{
            "question": "a?",
            "options": [1, "bare", {}, {"label": ""}, {"label": "\u{1b}"}, {"label": "x\u{202e}"}, {"label": "y"}]
        }]));
        let shown: Vec<_> = request.questions[0]
            .options
            .iter()
            .map(|o| o.label.as_str())
            .collect();
        assert_eq!(shown, ["x", "y"]);
        assert_eq!(request.raw[0].labels, ["x\u{202e}", "y"]);
        assert!(request.answerable);
    }

    #[test]
    fn a_question_left_out_or_said_twice_is_not_answered_from_here() {
        let left_out = one(json!([{"question": "a?"}, {"header": "no question"}]));
        assert_eq!((left_out.cut, left_out.answerable), (true, false));
        let twice = one(json!([{"question": "a?"}, {"question": " a? "}]));
        assert_eq!((twice.cut, twice.answerable), (false, false));
    }

    /// `questions` questions of `options` options, each text of the given length.
    fn sized(
        questions: usize,
        options: usize,
        [id, stage, question, header, label, description]: [usize; 6],
    ) -> CohorteStageRequest {
        let text = |n| "a".repeat(n);
        let option = json!({"label": text(label), "description": text(description)});
        let many: Vec<_> = (0..questions)
            .map(|i| {
                json!({
                    "question": format!("{i:02}{}", text(question - 2)),
                    "header": text(header),
                    "options": vec![option.clone(); options],
                })
            })
            .collect();
        let mut e = entry(&text(id), Value::from(many));
        e["stage"] = json!(text(stage));
        read(json!([e])).unwrap()
    }

    #[test]
    fn a_request_too_long_for_a_command_line_is_not_answered_from_here() {
        let answerable = |question: String, label: String| {
            let request = one(json!([
                {"question": question, "options": [{"label": label}]},
                {"question": "b".repeat(2_000)}
            ]));
            assert!(!request.cut);
            request.answerable
        };
        let text = |c: &str, n| c.repeat(n);
        assert!(answerable(text("a", 3_600), text("l", 300)));
        assert!(!answerable(text("a", 4_000), text("l", 300)));
        // A quote is escaped in the JSON, then again on the command line.
        assert!(!answerable(text("\"", 1_000), text("l", 300)));
        // Units of UTF-16, not characters.
        assert!(!answerable(text("\u{1f600}", 2_000), text("l", 300)));
    }

    #[test]
    fn what_is_past_a_limit_is_cut_and_cannot_be_answered() {
        let at = [200, 40, 4_000, 200, 300, 2_000];
        let one = sized(1, 1, at);
        assert_eq!((one.cut, one.answerable), (false, true));
        assert!(!sized(20, 20, at).cut);
        let many = sized(21, 1, at);
        assert_eq!((many.questions.len(), many.raw.len()), (20, 20));
        assert_eq!((many.cut, many.answerable), (true, false));
        let many = sized(1, 21, at);
        assert_eq!(
            (many.questions[0].options.len(), many.raw[0].labels.len()),
            (20, 20)
        );
        assert_eq!((many.cut, many.answerable), (true, false));
        for past in 0..at.len() {
            let mut lengths = at;
            lengths[past] += 1;
            let request = sized(1, 1, lengths);
            assert_eq!((request.cut, request.answerable), (true, false), "{past}");
            let q = &request.questions[0];
            let kept = [
                &request.id,
                request.stage.as_ref().unwrap(),
                &q.question,
                q.header.as_ref().unwrap(),
                &q.options[0].label,
                q.options[0].description.as_ref().unwrap(),
            ]
            .map(|text| text.chars().count());
            assert_eq!(kept, at, "{past}");
        }
    }
}
