//! FR-10 of specs/approve-a-plan-reply-to-the-lead-and-answer-chec.md: what a waiting lead asks,
//! read loosely from the `cohorte` answer. To show only.

use super::lane::{sanitize, sanitize_lines};
use serde::Serialize;
use serde_json::Value;

const MAX_QUESTIONS: usize = 20;
const MAX_QUESTION: usize = 4_000;
const MAX_HEADER: usize = 200;
const MAX_OPTIONS: usize = 20;
const MAX_LABEL: usize = 300;
const MAX_DESCRIPTION: usize = 2_000;
pub(super) const MAX_MESSAGE: usize = 8_000;

/// Exactly one of `questions` and `message`.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CohorteLeadAsk {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<CohorteLeadQuestion>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Something was left out or shortened to fit the limits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteLeadQuestion {
    pub question: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub multi_select: bool,
    pub options: Vec<CohorteLeadOption>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteLeadOption {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// `None`: Cohorte publishes neither form.
pub(super) fn lead_ask(value: &Value) -> Option<CohorteLeadAsk> {
    questions(&value["feature"]["questions"]).or_else(|| message(&value["rest"]["message"]))
}

/// Every question of the lead's unanswered entries, in Cohorte's order.
fn questions(entries: &Value) -> Option<CohorteLeadAsk> {
    let mut cut = false;
    let unanswered =
        items(entries).filter(|e| e["stage"].as_str() == Some("lead") && e["answers"].is_null());
    let questions = all_questions(unanswered, &mut cut);
    (!questions.is_empty()).then_some(CohorteLeadAsk {
        questions: Some(questions),
        message: None,
        cut,
    })
}

/// Every question of these entries, in order, within the limits.
pub(super) fn all_questions<'a>(
    entries: impl Iterator<Item = &'a Value>,
    cut: &mut bool,
) -> Vec<CohorteLeadQuestion> {
    let mut questions: Vec<_> = entries
        .flat_map(|e| items(&e["questions"]))
        .filter_map(|q| question(q, cut))
        .collect();
    *cut |= questions.len() > MAX_QUESTIONS;
    questions.truncate(MAX_QUESTIONS);
    questions
}

fn message(value: &Value) -> Option<CohorteLeadAsk> {
    let mut cut = false;
    let message = prose(value, MAX_MESSAGE, &mut cut)?;
    Some(CohorteLeadAsk {
        questions: None,
        message: Some(message),
        cut,
    })
}

fn question(value: &Value, cut: &mut bool) -> Option<CohorteLeadQuestion> {
    let question = prose(&value["question"], MAX_QUESTION, cut)?;
    let mut options: Vec<_> = items(&value["options"])
        .filter_map(|o| {
            Some(CohorteLeadOption {
                label: line(&o["label"], MAX_LABEL, cut)?,
                description: prose(&o["description"], MAX_DESCRIPTION, cut),
            })
        })
        .collect();
    *cut |= options.len() > MAX_OPTIONS;
    options.truncate(MAX_OPTIONS);
    Some(CohorteLeadQuestion {
        question,
        header: line(&value["header"], MAX_HEADER, cut),
        multi_select: value["multiSelect"].as_bool().unwrap_or(false),
        options,
    })
}

pub(super) fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// A one-line text; empty reads as absent.
pub(super) fn line(value: &Value, max: usize, cut: &mut bool) -> Option<String> {
    fit(sanitize(value.as_str()?, usize::MAX), max, cut)
}

/// The same, line breaks kept.
pub(super) fn prose(value: &Value, max: usize, cut: &mut bool) -> Option<String> {
    fit(sanitize_lines(value.as_str()?, usize::MAX), max, cut)
}

/// Cut at its end when over `max` characters, and said so.
pub(super) fn fit(mut text: String, max: usize, cut: &mut bool) -> Option<String> {
    if let Some((end, _)) = text.char_indices().nth(max) {
        *cut = true;
        text.truncate(text[..end].trim_end().len());
    }
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LEAD: &str = include_str!("fixtures/v1.10.0/status-lead.synthetic.json");

    fn value() -> Value {
        serde_json::from_str(LEAD).unwrap()
    }

    fn entry(questions: Value) -> Value {
        json!({"stage": "lead", "questions": questions})
    }

    /// What a lead that published these entries and this message asks.
    fn read(entries: Value, message: Value) -> Option<CohorteLeadAsk> {
        lead_ask(&json!({"feature": {"questions": entries}, "rest": {"message": message}}))
    }

    fn texts(ask: &CohorteLeadAsk) -> Vec<&str> {
        let questions = ask.questions.as_ref().expect("questions");
        questions.iter().map(|q| q.question.as_str()).collect()
    }

    #[test]
    fn its_questions_are_read_in_full_with_their_options() {
        let ask = lead_ask(&value()).unwrap();
        assert_eq!(
            serde_json::to_value(ask).unwrap(),
            json!({"questions": [
                {
                    "question": "Which columns go in the file?\nThe office named three.",
                    "header": "Columns",
                    "multiSelect": true,
                    "options": [
                        {"label": "Name", "description": "The patient's name"},
                        {"label": "Balance"}
                    ]
                },
                {"question": "Who may export?", "multiSelect": false, "options": []}
            ]})
        );
    }

    #[test]
    fn questions_win_over_the_message_and_the_message_over_nothing() {
        let asked = read(
            json!([entry(json!([{"question": "a?"}]))]),
            json!("the message"),
        )
        .unwrap();
        assert_eq!(
            (texts(&asked), asked.message.as_deref()),
            (vec!["a?"], None)
        );
        for entries in [json!(null), json!([]), json!([entry(json!([{}]))])] {
            let ask = read(entries.clone(), json!("one\r\ntwo")).unwrap();
            assert_eq!(
                serde_json::to_value(ask).unwrap(),
                json!({"message": "one\ntwo"}),
                "{entries}"
            );
        }
        for message in [json!(null), json!(""), json!(" \u{1b} "), json!(4)] {
            assert_eq!(read(json!([]), message.clone()), None, "{message}");
        }
        assert_eq!(lead_ask(&json!({})), None);
    }

    #[test]
    fn every_unanswered_entry_of_the_lead_is_read_in_order() {
        let ask = read(
            json!([
                entry(json!([{"question": "first"}])),
                {"stage": "lead", "answers": {}, "questions": [{"question": "answered"}]},
                {"stage": "lead", "answers": [], "questions": [{"question": "answered"}]},
                {"stage": "build", "questions": [{"question": "another stage"}]},
                {"questions": [{"question": "no stage"}]},
                {"stage": "lead", "answers": null, "questions": [{"question": "second"}]},
            ]),
            json!(null),
        )
        .unwrap();
        assert_eq!(texts(&ask), ["first", "second"]);
        assert!(!ask.cut);
    }

    #[test]
    fn what_has_another_shape_is_skipped() {
        let ask = read(
            json!([
                7,
                "lead",
                {"stage": "lead"},
                entry(json!("no list")),
                entry(json!([
                    null,
                    "text",
                    {"header": "no question"},
                    {"question": 3},
                    {
                        "question": "kept",
                        "header": 9,
                        "multiSelect": "yes",
                        "options": [1, "bare", {}, {"label": ""}, {"label": "a", "description": 2}]
                    },
                    {"question": "also", "options": "none"},
                ])),
            ]),
            json!(null),
        )
        .unwrap();
        assert_eq!(texts(&ask), ["kept", "also"]);
        assert!(!ask.cut);
        let kept = &ask.questions.unwrap()[0];
        assert_eq!((kept.header.as_ref(), kept.multi_select), (None, false));
        assert_eq!(
            kept.options,
            [CohorteLeadOption {
                label: "a".into(),
                description: None
            }]
        );
    }

    /// A lead with `questions` questions of `options` options, each text of the given length.
    fn sized(
        questions: usize,
        options: usize,
        [question, header, label, description]: [usize; 4],
    ) -> CohorteLeadAsk {
        let text = |n| "é".repeat(n);
        let option = json!({"label": text(label), "description": text(description)});
        let one = json!({
            "question": text(question),
            "header": text(header),
            "options": vec![option; options],
        });
        read(
            json!([entry(Value::from(vec![one; questions]))]),
            json!(null),
        )
        .unwrap()
    }

    #[test]
    fn what_is_past_a_limit_is_cut_and_said_to_be() {
        let at = [4_000, 200, 300, 2_000];
        assert!(!sized(20, 20, at).cut);
        assert!(!sized(1, 1, at).cut);

        let many = sized(21, 1, [1; 4]);
        assert_eq!((many.questions.unwrap().len(), many.cut), (20, true));
        let many = sized(1, 21, [1; 4]);
        assert!(many.cut);
        assert_eq!(many.questions.unwrap()[0].options.len(), 20);

        for past in 0..at.len() {
            let mut lengths = at;
            lengths[past] += 1;
            let ask = sized(1, 1, lengths);
            assert!(ask.cut, "{past}");
            let q = &ask.questions.unwrap()[0];
            let option = &q.options[0];
            let kept = [
                &q.question,
                q.header.as_ref().unwrap(),
                &option.label,
                option.description.as_ref().unwrap(),
            ]
            .map(|text| text.chars().count());
            assert_eq!(kept, at, "{past}");
        }

        let message = |n| read(json!([]), json!("m".repeat(n))).unwrap();
        assert!(!message(8_000).cut);
        let long = message(8_001);
        assert_eq!((long.message.unwrap().len(), long.cut), (8_000, true));
    }

    #[test]
    fn control_and_bidi_characters_are_removed() {
        let dirty = "a\u{1b}\u{202e}\u{2066}b\u{0}";
        let ask = read(
            json!([entry(json!([{
                "question": format!("{dirty}\nc"),
                "header": format!("{dirty}\nc"),
                "options": [{"label": format!("{dirty}\nc"), "description": format!("{dirty}\nc")}],
            }]))]),
            json!(null),
        )
        .unwrap();
        let q = &ask.questions.unwrap()[0];
        assert_eq!(q.question, "ab\nc");
        assert_eq!(q.header.as_deref(), Some("ab c"));
        assert_eq!(q.options[0].label, "ab c");
        assert_eq!(q.options[0].description.as_deref(), Some("ab\nc"));
        let message = read(json!([]), json!(dirty)).unwrap().message;
        assert_eq!(message.as_deref(), Some("ab"));
    }
}
