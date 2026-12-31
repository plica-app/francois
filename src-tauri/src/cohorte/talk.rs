//! Conversations with the product owner (specs/write-a-new-ticket-with-the-product-owner-from-t.md,
//! FR-1 and FR-2): `talks[]` read loosely, where each row goes, and finding one in the last known
//! state.

use super::document::Document;
use super::lane::{self, millis};
use super::lead_ask::{all_questions, items, prose, CohorteLeadQuestion, MAX_MESSAGE};
use super::read::valid_id;
use super::{comparable_root, title, CohorteLane, CohorteTextPart, GroupKey, Hub, Member};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const MAX_TITLE: usize = 200;
const MAX_NEED: usize = 6_000;
const MAX_ERROR: usize = 1_000;
/// Of the `filed` ones, per project.
const MAX_FILED: usize = 20;

/// Cohorte's word; `Unknown`: one this build does not know.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteTalkState {
    Writing,
    Asks,
    Waits,
    Filed,
    Failed,
    Lost,
    Unknown,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteTalk {
    pub run_id: String,
    pub project_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_parts: Option<Vec<CohorteTextPart>>,
    pub need: String,
    pub state: CohorteTalkState,
    /// Where its row goes; `None`: it has no row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane: Option<CohorteLane>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    pub questions: Vec<CohorteLeadQuestion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub tickets: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// One entry of `talks[]`, without its lane. `None`: not a conversation, or a dropped one.
pub(super) fn talk(value: &Value, project_id: &str) -> Option<CohorteTalk> {
    use CohorteTalkState as State;
    let run_id = value["runId"].as_str().filter(|id| valid_id(id))?;
    let state = match value["state"].as_str()? {
        "writing" => State::Writing,
        "asks" => State::Asks,
        "waits" => State::Waits,
        "filed" => State::Filed,
        "failed" => State::Failed,
        "lost" => State::Lost,
        "dropped" => return None,
        _ => State::Unknown,
    };
    let mut cut = false;
    let need = prose(&value["need"], MAX_NEED, &mut cut).unwrap_or_default();
    let (title, title_parts) = need
        .lines()
        .map(|line| title::line(line, MAX_TITLE))
        .find(|line| !line.plain.is_empty())
        .map_or_else(
            || (run_id.to_string(), None),
            |line| (line.plain, line.parts),
        );
    let questions = match state {
        State::Asks => all_questions(items(&value["questions"]), &mut cut),
        _ => Vec::new(),
    };
    let message = match state {
        State::Filed => None,
        _ => prose(&value["message"], MAX_MESSAGE, &mut cut),
    };
    let at = |name: &str| value[name].as_str().and_then(millis);
    Some(CohorteTalk {
        run_id: run_id.to_string(),
        project_id: project_id.to_string(),
        title,
        title_parts,
        need,
        state,
        lane: None,
        at: at("at"),
        since: at("since"),
        questions,
        message,
        error: prose(&value["error"], MAX_ERROR, &mut cut),
        tickets: items(&value["tickets"])
            .filter_map(Value::as_str)
            .filter(|id| valid_id(id))
            .map(String::from)
            .collect(),
        cut,
    })
}

/// The conversations of a document with the member each belongs to, read from `project.root`.
fn owned<'a>(document: &'a Document, members: &'a [Member]) -> Vec<(CohorteTalk, &'a Member)> {
    let local = members.first().is_some_and(|m| m.local);
    let mut roots: HashMap<&str, Vec<String>> = HashMap::new();
    document
        .talks
        .iter()
        .flatten()
        .filter_map(|value| {
            let written = value["project"]["root"].as_str()?;
            let root = roots
                .entry(written)
                .or_insert_with(|| comparable_root(written, local));
            let member = members.iter().find(|m| &m.root == root)?;
            Some((talk(value, &member.project_id)?, member))
        })
        .collect()
}

/// The conversations of one document that belong to `members`, in Cohorte's order.
pub(super) fn talks(document: &Document, members: &[Member]) -> Vec<CohorteTalk> {
    let owned = owned(document, members);
    if owned.is_empty() {
        return Vec::new();
    }
    let (_, entries) = lane::entries(document, members);
    let tickets: HashSet<(&str, &str)> = entries
        .iter()
        .filter(|e| e.ticket.is_some())
        .map(|e| (e.member.project_id.as_str(), e.id))
        .collect();
    let mut filed: HashMap<&str, usize> = HashMap::new();
    owned
        .into_iter()
        .filter_map(|(mut talk, member)| {
            let project = member.project_id.as_str();
            if talk.state == CohorteTalkState::Filed {
                let count = filed.entry(project).or_default();
                *count += 1;
                if *count > MAX_FILED {
                    return None;
                }
            }
            let written = talk
                .tickets
                .iter()
                .any(|id| tickets.contains(&(project, id.as_str())));
            talk.lane = lane_of(talk.state, written);
            Some(talk)
        })
        .collect()
}

/// FR-2. `written`: one of its tickets is in the same document.
fn lane_of(state: CohorteTalkState, written: bool) -> Option<CohorteLane> {
    use CohorteTalkState as State;
    match state {
        State::Asks | State::Waits | State::Failed | State::Lost => Some(CohorteLane::NeedsYou),
        State::Writing => Some(CohorteLane::Running),
        State::Filed if written => None,
        State::Filed | State::Unknown => Some(CohorteLane::Unknown),
    }
}

/// Whether the document has a conversation under the member's root.
pub(super) fn has_talks(document: &Document, member: &Member) -> bool {
    !owned(document, std::slice::from_ref(member)).is_empty()
}

impl Hub {
    /// Where the commands of a project run: its group and its root as the project has it.
    pub(super) fn project_of(&self, project_id: &str) -> Option<(GroupKey, String)> {
        let groups = self.lock();
        groups.by_key.iter().find_map(|(key, group)| {
            let member = group.members.iter().find(|m| m.project_id == project_id)?;
            Some((key.clone(), member.written.clone()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::document::{parse_hello, Hello};
    use super::*;
    use serde_json::json;
    use CohorteTalkState as S;

    const HELLO: &str = include_str!("fixtures/v1.12.0/hello-talks.synthetic.ndjson");

    fn document(line: &str) -> Document {
        match parse_hello(line) {
            Hello::Read(document) => document,
            other => panic!("not a hello: {other:?}"),
        }
    }

    fn members(all: &[(&str, &str)]) -> Vec<Member> {
        all.iter()
            .map(|(id, root)| Member::new(id, id, root))
            .collect()
    }

    #[test]
    fn the_title_loses_its_marks_and_the_need_stays_as_typed() {
        let of = |need: &str| {
            let talk = read(json!({"runId": "r-1", "state": "writing", "need": need})).unwrap();
            (talk.title, talk.need)
        };
        let (title, need) = of("`  `\n**Block** a `slot_x`\nplease");
        assert_eq!(title, "Block a slot_x");
        assert_eq!(need, "`  `\n**Block** a `slot_x`\nplease");
        assert_eq!(of("` `").0, "r-1");
    }

    fn read(entry: Value) -> Option<CohorteTalk> {
        talk(&entry, "p1")
    }

    fn entry(state: &str) -> Value {
        json!({"runId": "r-1", "need": "need", "state": state})
    }

    #[test]
    fn each_state_has_its_lane() {
        let found = talks(&document(HELLO.trim()), &members(&[("a", "/w/a")]));
        let got: Vec<_> = found
            .iter()
            .map(|t| (t.run_id.as_str(), t.state, t.lane))
            .collect();
        use CohorteLane::{NeedsYou, Running, Unknown};
        assert_eq!(
            got,
            [
                ("2b71f397", S::Asks, Some(NeedsYou)),
                ("w1", S::Writing, Some(Running)),
                ("q1", S::Waits, Some(NeedsYou)),
                ("f1", S::Failed, Some(NeedsYou)),
                ("l1", S::Lost, Some(NeedsYou)),
                ("d1", S::Filed, None),
                ("d2", S::Filed, Some(Unknown)),
                ("u1", S::Unknown, Some(Unknown)),
            ]
        );
    }

    #[test]
    fn a_conversation_is_read_in_full() {
        let found = talks(&document(HELLO.trim()), &members(&[("a", "/w/a")]));
        let asks = serde_json::to_value(&found[0]).unwrap();
        assert_eq!(
            asks,
            json!({
                "runId": "2b71f397",
                "projectId": "a",
                "title": "Let me block a slot for a break.",
                "need": "Let me block a slot for a break.\nThe calendar offers it to patients.",
                "state": "asks",
                "lane": "needsYou",
                "at": 1_798_279_200_000u64,
                "since": 1_798_279_320_000u64,
                "questions": [
                    {"question": "Who may block a slot?", "header": "Who", "multiSelect": false,
                     "options": [
                        {"label": "The practitioner", "description": "Only on their own calendar"},
                        {"label": "The office"}
                     ]},
                    {"question": "What else?", "multiSelect": false, "options": []}
                ],
                "message": "Two questions first.",
                "tickets": []
            })
        );
        assert_eq!(found[2].message.as_deref(), Some("Tell me more."));
        assert_eq!(found[3].error.as_deref(), Some("The model stopped."));
        // A filed one carries neither questions nor message.
        assert_eq!(
            (found[5].message.clone(), found[5].questions.len()),
            (None, 0)
        );
        assert_eq!(found[5].tickets, ["slot-break"]);
        let filed = serde_json::to_value(&found[5]).unwrap();
        assert!(filed.get("lane").is_none() && filed.get("cut").is_none());
    }

    #[test]
    fn a_shortened_talk_with_an_unrecognised_state_says_both() {
        let mut e = entry("sleeping");
        e["need"] = json!("n".repeat(MAX_NEED + 1));
        let written = serde_json::to_value(read(e).unwrap()).unwrap();
        assert_eq!(
            (&written["cut"], &written["state"]),
            (&json!(true), &json!("unknown"))
        );
    }

    #[test]
    fn questions_are_read_only_while_it_asks() {
        let mut waits = entry("waits");
        waits["questions"] = json!([{"questions": [{"question": "a?"}]}]);
        assert!(read(waits).unwrap().questions.is_empty());
    }

    #[test]
    fn a_bad_entry_is_skipped_and_a_missing_field_is_absent() {
        for bad in [
            json!(7),
            json!({}),
            json!({"need": "n", "state": "waits"}),
            json!({"runId": "-x", "state": "waits"}),
            json!({"runId": "a b", "state": "waits"}),
            json!({"runId": "r-1"}),
            json!({"runId": "r-1", "state": 3}),
            json!({"runId": "r-1", "state": "dropped"}),
        ] {
            assert_eq!(read(bad.clone()), None, "{bad}");
        }
        let bare = read(json!({
            "runId": "r-1", "state": "waits", "need": 4, "at": "yesterday", "since": null,
            "message": "", "error": 2, "tickets": [1, "--x", "t-1"]
        }))
        .unwrap();
        assert_eq!((bare.title.as_str(), bare.need.as_str()), ("r-1", ""));
        assert_eq!(
            (bare.at, bare.since, bare.message, bare.error),
            (None, None, None, None)
        );
        assert_eq!((bare.tickets, bare.cut), (vec!["t-1".to_string()], false));
    }

    #[test]
    fn what_is_past_a_limit_is_cut_and_said_to_be() {
        let text = |n: usize| "é".repeat(n);
        let count = |s: &str| s.chars().count();
        let with = |state: &str, field: &str, value: Value| {
            let mut e = entry(state);
            e[field] = value;
            read(e).unwrap()
        };
        let need = with("waits", "need", json!(text(6_000)));
        assert_eq!((count(&need.need), need.cut), (6_000, false));
        let need = with("waits", "need", json!(text(6_001)));
        assert_eq!((count(&need.need), need.cut), (6_000, true));
        assert_eq!(count(&need.title), 200);

        let message = with("waits", "message", json!(text(8_000)));
        assert!(!message.cut);
        let message = with("waits", "message", json!(text(8_001)));
        assert_eq!(
            (count(&message.message.unwrap()), message.cut),
            (8_000, true)
        );

        let error = with("failed", "error", json!(text(1_000)));
        assert!(!error.cut);
        let error = with("failed", "error", json!(text(1_001)));
        assert_eq!((count(&error.error.unwrap()), error.cut), (1_000, true));

        let many = |n: usize| json!([{"questions": vec![json!({"question": "q"}); n]}]);
        let at = with("asks", "questions", many(20));
        assert_eq!((at.questions.len(), at.cut), (20, false));
        let past = with("asks", "questions", many(21));
        assert_eq!((past.questions.len(), past.cut), (20, true));
    }

    #[test]
    fn texts_are_sanitized_with_line_breaks_kept() {
        let mut e = entry("failed");
        e["need"] = json!("a\u{1b}\u{202e}\r\nb");
        e["error"] = json!("c\u{0}\nd");
        let talk = read(e).unwrap();
        assert_eq!((talk.need.as_str(), talk.title.as_str()), ("a\nb", "a"));
        assert_eq!(talk.error.as_deref(), Some("c\nd"));
    }

    #[test]
    fn absent_empty_and_malformed_talks_differ() {
        let line = |talks: &str| {
            document(&format!(
                r#"{{"schema":"cohorte.watch-event/1","type":"hello"{talks}}}"#
            ))
        };
        assert!(line("").talks.is_none());
        assert!(line(r#","talks":null"#).talks.is_none());
        assert!(line(r#","talks":{}"#).talks.is_none());
        assert_eq!(line(r#","talks":[]"#).talks.map(|t| t.len()), Some(0));
        let bad = line(r#","talks":[1,{"runId":"r","state":"waits"}]"#);
        // No project: it is no member's.
        assert!(talks(&bad, &members(&[("a", "/w/a")])).is_empty());
    }

    #[test]
    fn two_projects_in_one_folder_each_have_their_own() {
        let entry = |root: &str, id: &str| json!({"project": {"root": root}, "runId": id, "state": "waits"});
        let line = json!({
            "schema": "cohorte.watch-event/1", "type": "hello",
            "tickets": [{"project": {"root": "/w/b"}, "id": "t-1", "status": "validate"}],
            "talks": [
                entry("/w/a", "a1"),
                entry("/w/b", "b1"),
                {"project": {"root": "/w/a"}, "runId": "a2", "state": "filed", "tickets": ["t-1"]},
                entry("/w/other", "c1"),
            ],
        });
        let found = talks(
            &document(&line.to_string()),
            &members(&[("a", "/w/a"), ("b", "/w/b")]),
        );
        let got: Vec<_> = found
            .iter()
            .map(|t| (t.project_id.as_str(), t.run_id.as_str(), t.lane))
            .collect();
        use CohorteLane::{NeedsYou, Unknown};
        assert_eq!(
            got,
            [
                ("a", "a1", Some(NeedsYou)),
                ("b", "b1", Some(NeedsYou)),
                // Its ticket is another project's.
                ("a", "a2", Some(Unknown)),
            ]
        );
    }

    #[test]
    fn only_the_20_newest_filed_of_each_project_are_kept() {
        let entry = |root: &str, id: String, state: &str| json!({"project": {"root": root}, "runId": id, "state": state});
        let mut all: Vec<_> = (0..25)
            .map(|n| entry("/w/a", format!("a{n}"), "filed"))
            .collect();
        all.extend((0..3).map(|n| entry("/w/b", format!("b{n}"), "filed")));
        all.push(entry("/w/a", "open".into(), "waits"));
        let line = json!({"schema": "cohorte.watch-event/1", "type": "hello", "talks": all});
        let found = talks(
            &document(&line.to_string()),
            &members(&[("a", "/w/a"), ("b", "/w/b")]),
        );
        let ids: Vec<_> = found.iter().map(|t| t.run_id.as_str()).collect();
        assert_eq!(ids.len(), 20 + 3 + 1);
        assert!(ids.contains(&"a19") && !ids.contains(&"a20") && ids.contains(&"open"));
    }

    #[test]
    fn a_conversation_is_something_of_the_project() {
        let document = document(HELLO.trim());
        assert!(has_talks(&document, &Member::new("a", "a", "/w/a")));
        assert!(!has_talks(&document, &Member::new("b", "b", "/w/b")));
    }
}
