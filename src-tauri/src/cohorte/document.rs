//! FR-4: the `hello` line of `cohorte watch --json` — the only shape state comes from. Tolerant:
//! unknown fields are ignored, optional ones may be absent, one bad entry is skipped.

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

const SCHEMA_PREFIX: &str = "cohorte.watch-event/";
const SCHEMA_MAJOR: u64 = 1;

#[derive(Deserialize, Clone, Debug, Default)]
pub(super) struct ProjectRef {
    pub(super) root: String,
}

#[derive(Deserialize, Clone, Debug)]
pub(super) struct Feature {
    pub(super) project: ProjectRef,
    pub(super) id: String,
    #[serde(rename = "ticketId", default)]
    pub(super) ticket_id: Option<String>,
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(default)]
    pub(super) phase: Option<String>,
    #[serde(default)]
    pub(super) checkpoint: Value,
    #[serde(default)]
    pub(super) pr: Value,
    #[serde(default)]
    pub(super) driver: Value,
    /// Untyped so that a wrong type never drops the feature.
    #[serde(default)]
    pub(super) lost: Value,
}

impl Feature {
    /// Only Cohorte says it; anything but `true` is not lost.
    pub(super) fn is_lost(&self) -> bool {
        self.lost.as_bool() == Some(true)
    }
}

#[derive(Deserialize, Clone, Debug)]
pub(super) struct Ticket {
    pub(super) project: ProjectRef,
    pub(super) id: String,
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(rename = "type", default)]
    pub(super) kind: Option<String>,
    #[serde(default)]
    pub(super) status: Option<String>,
    /// The tracker's key. Untyped so that a wrong type never drops the ticket.
    #[serde(default)]
    pub(super) key: Value,
    /// The three below are Cohorte 1.18's, as untyped as `key`.
    #[serde(default)]
    pub(super) parent: Value,
    #[serde(default)]
    pub(super) priority: Value,
    #[serde(rename = "dependsOn", default)]
    pub(super) depends_on: Value,
}

#[derive(Deserialize, Clone, Debug)]
pub(super) struct Wait {
    pub(super) project: ProjectRef,
    #[serde(default)]
    pub(super) kind: Option<String>,
    #[serde(default)]
    pub(super) feature: Option<String>,
    #[serde(rename = "ref", default)]
    pub(super) reference: Option<String>,
    #[serde(default)]
    pub(super) detail: Option<String>,
    #[serde(default)]
    pub(super) at: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub(super) struct RunEpic {
    pub(super) id: String,
}

/// A run of an epic. Untyped beyond what names it, so that a wrong type never drops it.
#[derive(Deserialize, Clone, Debug)]
pub(super) struct Run {
    pub(super) project: ProjectRef,
    pub(super) epic: RunEpic,
    #[serde(default)]
    pub(super) state: Value,
    #[serde(default)]
    pub(super) running: Value,
    #[serde(default)]
    pub(super) tickets: Value,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Document {
    pub(super) features: Vec<Feature>,
    pub(super) tickets: Vec<Ticket>,
    pub(super) waiting: Vec<Wait>,
    /// Read by `talk`. `None`: not published (before 1.12), which an empty list is not.
    pub(super) talks: Option<Vec<Value>>,
    pub(super) runs: Vec<Run>,
    /// FR-1 of the grouped backlog: a ticket has the property `parent`, even null (1.18).
    pub(super) grouped: bool,
}

#[derive(Debug)]
pub(super) enum Hello {
    Read(Document),
    /// A watch schema of a later major than this build reads; retried only on demand.
    Newer(String),
    Invalid,
}

pub(super) fn parse_hello(line: &str) -> Hello {
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return Hello::Invalid;
    };
    let Some(schema) = value.get("schema").and_then(Value::as_str) else {
        return Hello::Invalid;
    };
    let major = schema
        .strip_prefix(SCHEMA_PREFIX)
        .and_then(|rest| rest.split('.').next())
        .and_then(|major| major.parse::<u64>().ok());
    match major {
        Some(SCHEMA_MAJOR) => {}
        Some(major) if major > SCHEMA_MAJOR => return Hello::Newer(schema.to_string()),
        _ => return Hello::Invalid,
    }
    if value.get("type").and_then(Value::as_str) != Some("hello") {
        return Hello::Invalid;
    }
    Hello::Read(Document {
        features: entries(&value, "features"),
        tickets: entries(&value, "tickets"),
        waiting: entries(&value, "waiting"),
        talks: value.get("talks").and_then(Value::as_array).cloned(),
        runs: entries(&value, "runs"),
        // On the raw JSON: a missing property and a null one do not read the same.
        grouped: value
            .get("tickets")
            .and_then(Value::as_array)
            .is_some_and(|tickets| tickets.iter().any(|t| t.get("parent").is_some())),
    })
}

fn entries<T: DeserializeOwned>(value: &Value, key: &str) -> Vec<T> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| T::deserialize(entry).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTURE: &str = include_str!("fixtures/v1.0.1/watch-pr-merged.ndjson");
    const SYNTHETIC: &str = include_str!("fixtures/v1.0.1/hello-waits.synthetic.ndjson");

    fn read(line: &str) -> Document {
        match parse_hello(line) {
            Hello::Read(document) => document,
            other => panic!("not a hello: {other:?}"),
        }
    }

    #[test]
    fn the_captured_hello_line_is_read() {
        let document = read(CAPTURE.lines().next().unwrap());
        assert_eq!(document.features.len(), 3);
        assert_eq!(document.tickets.len(), 5);
        assert_eq!(document.waiting.len(), 1);
        assert_eq!(document.waiting[0].kind.as_deref(), Some("pr"));
        assert_eq!(document.features[2].ticket_id.as_deref(), Some("adopt-43"));
    }

    #[test]
    fn a_later_line_is_not_a_snapshot() {
        let change = CAPTURE.lines().nth(1).unwrap();
        assert!(matches!(parse_hello(change), Hello::Invalid));
    }

    #[test]
    fn unknown_fields_are_ignored_and_one_bad_entry_is_skipped() {
        let document = read(SYNTHETIC.trim());
        assert_eq!(document.features.len(), 8);
    }

    #[test]
    fn missing_arrays_read_as_empty() {
        let document = read(r#"{"schema":"cohorte.watch-event/1","type":"hello"}"#);
        assert!(document.features.is_empty() && document.tickets.is_empty());
    }

    #[test]
    fn only_a_later_watch_major_is_newer_and_the_rest_is_invalid() {
        for schema in ["cohorte.watch-event/2", "cohorte.watch-event/12.3"] {
            let line = format!(r#"{{"schema":"{schema}","type":"hello"}}"#);
            let Hello::Newer(seen) = parse_hello(&line) else {
                panic!("not newer: {schema}");
            };
            assert_eq!(seen, schema);
        }
        for line in [
            "",
            "unknown command: watch",
            r#"{"type":"hello"}"#,
            r#"{"schema":"something-else/2","type":"hello"}"#,
            r#"{"schema":"cohorte.watch-event/0","type":"hello"}"#,
            r#"{"schema":"cohorte.watch-event/next","type":"hello"}"#,
        ] {
            assert!(matches!(parse_hello(line), Hello::Invalid), "{line}");
        }
    }
}
