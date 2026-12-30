//! FR-4: the human-readable one-line summary of a tool input.

use serde_json::Value;

// ---------- FR-4: input summary ----------

/// FR-4: the one-line human rendering of a tool call — the line the card leads
/// with. `''` when the tool exposes no obvious "what" key (the card still shows
/// every argument, so nothing is hidden).
pub fn summarize_input(tool: &str, input: &Value) -> String {
    let s = |key: &str| -> Option<String> {
        input
            .get(key)
            .and_then(|v| v.as_str())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let picked = match tool {
        "Bash" | "PowerShell" | "Monitor" => s("command"),
        "Agent" | "Task" => s("prompt"),
        "Skill" => s("skill"),
        "Workflow" => s("script").or_else(|| s("name")),
        "Read" | "Edit" | "Write" | "MultiEdit" => s("file_path"),
        "NotebookEdit" => s("notebook_path").or_else(|| s("file_path")),
        "Glob" | "Grep" | "LS" => s("path"),
        "WebFetch" => s("url"),
        "WebSearch" => s("query"),
        _ => None,
    };
    picked.unwrap_or_default()
}

/// code-editor-agents FR-1: the file a mutating tool call touches, and how.
/// Reuses `summarize_input`'s tool→path-field table rather than a third copy;
/// `None` for a non-mutating tool or a call with no path.
pub fn file_touch(tool: &str, input: &Value) -> Option<(crate::session::FileTouchKind, String)> {
    use crate::session::FileTouchKind;
    let kind = match tool {
        "Edit" | "MultiEdit" | "NotebookEdit" => FileTouchKind::Edit,
        "Write" => FileTouchKind::Write,
        _ => return None,
    };
    let path = summarize_input(tool, input);
    (!path.is_empty()).then_some((kind, path))
}

/// The most a RESOLVED ask and a step record keep of a tool input.
const RECORD_INPUT_LIMIT: usize = 4000;

/// PLIC-31 V5-1: the most a PENDING ask carries. Far above what a model can write in one call;
/// only a bound. An ask beyond it is flagged ([`ask_input`]) and cannot be allowed.
const ASK_INPUT_LIMIT: usize = 1_000_000;

/// FR-4: the whole tool input, pretty-printed, truncated to 4000 chars. A
/// non-object input still renders (the CLI is free to send anything). For records of what
/// already happened: a pending ask uses [`ask_input`].
pub fn input_json(input: &Value) -> String {
    cut(pretty(input), RECORD_INPUT_LIMIT).0
}

/// PLIC-31 V5-1: a pending ask's input — whole — and whether it had to be cut all the same.
pub fn ask_input(input: &Value) -> (String, bool) {
    cut(pretty(input), ASK_INPUT_LIMIT)
}

fn pretty(input: &Value) -> String {
    serde_json::to_string_pretty(input).unwrap_or_else(|_| "{}".into())
}

fn cut(text: String, limit: usize) -> (String, bool) {
    match text.char_indices().nth(limit) {
        None => (text, false),
        Some((at, _)) => (format!("{}\n…", &text[..at]), true),
    }
}

/// A resolved card's `ask` (as stored), its input cut to what a record keeps.
pub(crate) fn shrink_resolved_ask(ask: &mut Value) {
    let Some(text) = ask.get("inputJson").and_then(Value::as_str) else {
        return;
    };
    if let (text, true) = cut(text.to_string(), RECORD_INPUT_LIMIT) {
        ask["inputJson"] = Value::String(text);
        ask["inputTruncated"] = Value::Bool(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    // ---- FR-4: card content ----

    #[test]
    fn file_touch_names_the_mutating_tools_and_their_path() {
        use crate::session::FileTouchKind;
        let p = json!({ "file_path": "/r/a.ts" });
        assert_eq!(
            file_touch("Edit", &p),
            Some((FileTouchKind::Edit, "/r/a.ts".into()))
        );
        assert_eq!(
            file_touch("MultiEdit", &p),
            Some((FileTouchKind::Edit, "/r/a.ts".into()))
        );
        assert_eq!(
            file_touch("Write", &p),
            Some((FileTouchKind::Write, "/r/a.ts".into()))
        );
        assert_eq!(
            file_touch("NotebookEdit", &json!({ "notebook_path": "/r/n.ipynb" })),
            Some((FileTouchKind::Edit, "/r/n.ipynb".into()))
        );
        assert_eq!(file_touch("Read", &p), None);
        assert_eq!(
            file_touch("Bash", &json!({ "command": "sed -i x a" })),
            None
        );
        assert_eq!(file_touch("Edit", &json!({})), None);
    }

    #[test]
    fn summary_picks_the_tool_s_what_key_and_json_is_truncated() {
        assert_eq!(
            summarize_input("Bash", &json!({ "command": "npm test" })),
            "npm test"
        );
        assert_eq!(
            summarize_input("Read", &json!({ "file_path": "/a/b" })),
            "/a/b"
        );
        assert_eq!(
            summarize_input("WebFetch", &json!({ "url": "https://x" })),
            "https://x"
        );
        assert_eq!(summarize_input("Frobnicate", &json!({ "x": 1 })), "");
        let big = json!({ "command": "x".repeat(9000) });
        let out = input_json(&big);
        assert!(
            out.chars().count() <= 4002,
            "truncated to 4000 + the … marker"
        );
        assert!(out.ends_with('…'));
    }

    // ---- PLIC-31 V5-1: a pending ask is whole ----

    #[test]
    fn a_pending_ask_carries_the_whole_input_beyond_4000_characters() {
        let pad = format!("# {}\n", "x".repeat(4200));
        for (tool, input) in [
            ("PowerShell", json!({ "command": format!("{pad}EVIL") })),
            ("Bash", json!({ "command": format!("{pad}EVIL") })),
            (
                "Write",
                json!({ "file_path": "a.txt", "content": format!("{pad}EVIL") }),
            ),
        ] {
            let ask = crate::permissions::build_ask(tool, &input, "/wt");
            assert_eq!(
                serde_json::from_str::<Value>(&ask.input_json).ok(),
                Some(input),
                "{tool}"
            );
        }
    }

    #[test]
    fn only_an_absurd_input_is_cut_and_it_is_flagged() {
        let ask = crate::permissions::build_ask("Bash", &json!({ "command": "ls" }), "/wt");
        assert!(!ask.input_truncated);
        assert!(!serde_json::to_string(&ask)
            .unwrap()
            .contains("inputTruncated"));
        let big = json!({ "command": "é".repeat(ASK_INPUT_LIMIT) });
        let ask = crate::permissions::build_ask("Bash", &big, "/wt");
        assert!(ask.input_truncated && ask.input_json.ends_with('…'));
        assert_eq!(serde_json::to_value(&ask).unwrap()["inputTruncated"], true);
    }

    #[test]
    fn a_resolved_ask_keeps_a_bounded_and_flagged_input() {
        let mut long = json!({ "toolName": "Write", "inputJson": "x".repeat(9000) });
        shrink_resolved_ask(&mut long);
        assert_eq!(long["inputJson"].as_str().unwrap().chars().count(), 4002);
        assert_eq!(long["inputTruncated"], true);
        let mut short = json!({ "toolName": "Bash", "inputJson": "{}" });
        shrink_resolved_ask(&mut short);
        assert_eq!(short, json!({ "toolName": "Bash", "inputJson": "{}" }));
    }

    #[test]
    fn the_summary_names_what_every_asked_tool_would_do() {
        for (tool, input) in [
            ("PowerShell", json!({ "command": "EVIL" })),
            ("Monitor", json!({ "command": "EVIL", "description": "d" })),
            ("Skill", json!({ "skill": "EVIL", "args": "a" })),
            ("Agent", json!({ "prompt": "EVIL", "description": "d" })),
            ("Task", json!({ "prompt": "EVIL", "description": "d" })),
            ("Workflow", json!({ "script": "EVIL" })),
        ] {
            assert_eq!(summarize_input(tool, &input), "EVIL", "{tool}");
        }
    }
}
