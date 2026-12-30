use super::*;
use crate::cohorte::command::{path_command_from, wsl_args, Kind};
use crate::cohorte::testutil::*;
use crate::cohorte::GroupKey;
use serde_json::{json, Value};
use std::cell::Cell;
use std::path::Path;

const DETAIL: &str = include_str!("fixtures/v1.16.0/ticket-detail.json");
const DIFF: &str = include_str!("fixtures/v1.16.0/ticket-diff.json");

fn more_of(value: Value) -> Value {
    serde_json::to_value(parse_more(value.to_string().as_bytes())).unwrap()
}

fn changes_of(changes: Value) -> Value {
    let answer = json!({"schema": "cohorte.ticket-detail/1", "detail": {"changes": changes}});
    more_of(answer)["changes"].clone()
}

fn diff_value(value: Value) -> Option<Value> {
    parse_diff(value.to_string().as_bytes(), "a.rs").map(|d| serde_json::to_value(d).unwrap())
}

fn diff_of_lines(lines: Value, note: &str) -> Value {
    diff_value(
        json!({"schema": "cohorte.ticket-diff/1", "path": "a.rs", "state": "changed",
                      "lines": lines, "note": note}),
    )
    .unwrap()
}

fn file(path: &str) -> Value {
    json!({"path": path, "status": "M", "plus": 1, "minus": 0, "binary": false})
}

// ---------- the list ----------

#[test]
fn the_real_answer_reads_into_the_contract_shape() {
    let more = serde_json::to_value(parse_more(DETAIL.as_bytes())).unwrap();
    let changes = &more["changes"];
    assert_eq!(changes["files"], 5);
    assert_eq!(changes["more"], 0);
    assert!(changes.get("error").is_none());
    assert_eq!(
        changes["groups"][0],
        json!({"name": "contract", "additions": 69, "deletions": 0, "files": [
            {"path": "contract/cohorte-tickets.ts", "status": "modified",
             "additions": 69, "deletions": 0, "binary": false}
        ]})
    );
    assert_eq!(changes["groups"][1]["files"][0]["status"], "added");
    assert_eq!(changes["groups"][2]["name"], "project root");
}

#[test]
fn uncounted_binary_and_deleted_files_are_said() {
    let files = json!([
        {"path": "a", "status": "D", "plus": 0, "minus": 4, "binary": false},
        {"path": "b", "status": "M", "plus": 0, "minus": 0, "binary": true},
        {"path": "c", "status": "A", "plus": 0, "minus": 0, "binary": false, "uncounted": true},
        {"path": "d", "status": "M", "plus": null, "binary": false},
        {"path": "e", "status": "R", "plus": 1, "minus": 1, "binary": false},
    ]);
    let changes = changes_of(json!({"groups": [{"name": "g", "plus": 1, "minus": 5,
                                    "files": files}], "files": 5, "more": 0}));
    let read = &changes["groups"][0]["files"];
    assert_eq!(read[0]["status"], "deleted");
    assert!(read[0].get("uncounted").is_none());
    assert_eq!(read[1]["binary"], true);
    assert!(read[1].get("uncounted").is_none());
    assert_eq!(read[2]["uncounted"], true);
    assert_eq!(read[3]["uncounted"], true);
    assert_eq!(read[4]["status"], "modified");
}

#[test]
fn a_worktree_that_is_gone_has_words_and_no_groups() {
    let changes = changes_of(json!({"groups": [{"name": "g", "files": [file("a")]}],
                                    "files": 0, "more": 0,
                                    "error": "its worktree\u{202e} is gone"}));
    assert_eq!(
        changes,
        json!({"groups": [], "files": 0, "more": 0, "error": "its worktree is gone"})
    );
    let long = changes_of(json!({"error": "x".repeat(900)}));
    assert_eq!(long["error"].as_str().unwrap().len(), 300);
}

#[test]
fn past_the_limit_files_are_counted_in_more() {
    let group = |name: &str, n: usize| {
        let files: Vec<_> = (0..n).map(|i| file(&format!("{name}/{i}"))).collect();
        json!({"name": name, "files": files, "plus": n, "minus": 0})
    };
    let changes = changes_of(json!({
        "groups": [group("a", 1500), group("b", 600), group("c", 1)],
        "files": 2111, "more": 10,
    }));
    let groups = changes["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1]["files"].as_array().unwrap().len(), 500);
    assert_eq!(changes["files"], 2111);
    assert_eq!(changes["more"], 111);
}

#[test]
fn a_hostile_path_and_name_are_shown_on_one_line() {
    let changes = changes_of(
        json!({"groups": [{"name": format!("g\u{1b}\n{}", "n".repeat(300)),
        "files": [file("a\u{202e}b\nc\td"), file(""), file(&"p".repeat(1001))]}],
        "files": 3, "more": 0}),
    );
    let group = &changes["groups"][0];
    assert_eq!(group["name"].as_str().unwrap().chars().count(), 200);
    assert_eq!(group["files"].as_array().unwrap().len(), 1);
    assert_eq!(group["files"][0]["path"], "a<U+202E>b<U+000A>c<U+0009>d");
    // The two that cannot be listed are counted.
    assert_eq!(changes["more"], 2);
}

#[test]
fn an_answer_that_is_not_the_detail_of_major_1_says_nothing() {
    let changes = json!({"groups": [], "files": 0, "more": 0});
    for answer in [
        // An older Cohorte ignores `--detail`.
        json!({"schema": "cohorte.ticket-show/1", "ticket": {}}),
        json!({"schema": "cohorte.ticket-detail/2", "detail": {"changes": changes}}),
        json!({"schema": "cohorte.error/1", "error": {"message": "no"}}),
        // Never taken: no worktree on record.
        json!({"schema": "cohorte.ticket-detail/1", "detail": {"changes": null}}),
        json!({"schema": "cohorte.ticket-detail/1", "detail": {}}),
    ] {
        assert_eq!(more_of(answer.clone()), json!({}), "{answer}");
    }
    assert_eq!(parse_more(b"not json"), CohorteTicketMore::default());
}

// ---------- one file ----------

#[test]
fn the_real_diff_keeps_cohortes_numbers_across_two_hunks() {
    let diff = parse_diff(DIFF.as_bytes(), "contract/cohorte-tickets.ts").unwrap();
    let diff = serde_json::to_value(diff).unwrap();
    assert_eq!(diff["path"], "contract/cohorte-tickets.ts");
    assert!(diff.get("note").is_none() && diff.get("cut").is_none());
    let lines = diff["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 32);
    assert_eq!(lines[0], json!({"kind": "hunk", "text": "lines 4–11"}));
    assert_eq!(lines[1]["kind"], "ctx");
    assert_eq!(
        (&lines[1]["oldNo"], &lines[1]["newNo"]),
        (&json!(4), &json!(4))
    );
    assert_eq!(lines[4]["kind"], "add");
    assert_eq!(lines[4]["newNo"], 7);
    assert!(lines[4].get("oldNo").is_none());
    let removed = lines.iter().find(|l| l["kind"] == "del").unwrap();
    assert_eq!(removed["oldNo"], 383);
    assert!(removed.get("newNo").is_none());
}

#[test]
fn notes_are_kept_and_an_empty_one_is_absent() {
    let both = diff_of_lines(
        json!([{"s": "+", "o": null, "n": 1, "t": "a"},
               {"note": "no line break at the end of the file"}]),
        "The rest of this file is not shown.",
    );
    assert_eq!(
        both["lines"][1],
        json!({"kind": "note", "text": "no line break at the end of the file"})
    );
    assert_eq!(both["note"], "The rest of this file is not shown.");
    let note_only = diff_of_lines(json!([]), "A binary file: it has no lines to read.");
    assert_eq!(note_only["lines"], json!([]));
    assert_eq!(note_only["note"], "A binary file: it has no lines to read.");
    assert_eq!(
        diff_of_lines(json!([]), ""),
        json!({"path": "a.rs", "lines": []})
    );
}

#[test]
fn an_entry_that_is_none_of_the_three_is_skipped() {
    let diff = diff_of_lines(
        json!([{}, {"s": "?", "t": "a"}, {"s": "+", "n": 1}, "text", null,
               {"s": " ", "o": 1, "n": 1, "t": "kept"}]),
        "",
    );
    assert_eq!(diff["lines"].as_array().unwrap().len(), 1);
}

#[test]
fn another_schema_or_major_is_not_a_diff() {
    for answer in [
        json!({"schema": "cohorte.ticket-diff/2", "lines": []}),
        json!({"schema": "cohorte.ticket-show/1", "lines": []}),
        json!({"schema": "cohorte.error/1", "error": {"message": "no"}}),
        json!({}),
    ] {
        assert_eq!(diff_value(answer.clone()), None, "{answer}");
    }
    assert!(parse_diff(b"nope", "a").is_none());
}

#[test]
fn code_keeps_its_indentation_and_shows_what_hides() {
    let text = "\t  if a { \u{202e}\u{2066}\u{1b}\u{200f}\u{0}  ";
    let diff = diff_of_lines(json!([{"s": " ", "o": 1, "n": 1, "t": text}]), "");
    assert_eq!(
        diff["lines"][0]["text"],
        "\t  if a { <U+202E><U+2066><U+001B><U+200F><U+0000>  "
    );
}

#[test]
fn a_long_line_is_cut_at_2000_characters_without_splitting_a_mark() {
    let long = "é".repeat(3000);
    let marked = format!("{}\u{202e}tail", "x".repeat(1995));
    let diff = diff_of_lines(
        json!([{"hunk": long}, {"s": "+", "n": 1, "t": marked}]),
        &"n".repeat(900),
    );
    assert_eq!(
        diff["lines"][0]["text"].as_str().unwrap().chars().count(),
        2000
    );
    assert_eq!(diff["lines"][1]["text"], "x".repeat(1995));
    assert_eq!(diff["note"].as_str().unwrap().len(), 300);
}

#[test]
fn past_5000_lines_the_diff_says_it_is_cut() {
    let lines = |n: usize| {
        let lines: Vec<_> = (0..n)
            .map(|i| json!({"s": "+", "n": i, "t": "a"}))
            .collect();
        diff_of_lines(Value::from(lines), "")
    };
    let all = lines(5000);
    assert_eq!(all["lines"].as_array().unwrap().len(), 5000);
    assert!(all.get("cut").is_none());
    let cut = lines(5001);
    assert_eq!(cut["lines"].as_array().unwrap().len(), 5000);
    assert_eq!(cut["cut"], true);
}

// ---------- the path ----------

const REFUSED: [&str; 12] = [
    "",
    "/etc/passwd",
    "\\\\server\\share",
    "C:/a",
    "-x",
    "--json",
    "..",
    "../a",
    "a/../b",
    "a\\..\\b",
    "a\nb",
    "a\u{0}b",
];

fn located() -> Located {
    Located {
        key: GroupKey::new(None, None),
        root: "/w/app".into(),
        feature_id: Some("f-1".into()),
        lost: false,
    }
}

#[test]
fn a_refused_path_starts_nothing() {
    let started = Cell::new(0);
    let commands = |_: &GroupKey, _: &[String]| {
        started.set(started.get() + 1);
        None
    };
    let long = "a".repeat(1001);
    for path in REFUSED.iter().copied().chain([long.as_str()]) {
        let error = diff_from(&located(), "t-1", path, &commands).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput, "{path:?}");
    }
    assert_eq!(started.get(), 0);
    for path in ["a", "a b/[...slug]..ts", "a&b%PATH%.rs", &"a".repeat(1000)] {
        assert!(valid_path(path), "{path:?}");
    }
}

#[test]
fn an_install_that_cannot_receive_the_path_starts_nothing() {
    let error = diff_from(&located(), "t-1", "a.rs", &|_, _| None).unwrap_err();
    assert_eq!(error.code, ErrorCode::CohorteReadFailed);
}

const PATH: &str = "src/a b & %PATH%.rs";

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn diff_words(root: &str) -> Vec<String> {
    words(&["ticket", "diff", "t-1", PATH, "--json", "--project", root])
}

#[test]
fn on_macos_and_linux_the_path_is_one_argument() {
    let key = GroupKey::new(None, None);
    let args = diff_args("t-1", PATH, "/w/app");
    assert_eq!(args, diff_words("/w/app"));
    let built = path_command_from(&key, &args, Path::new("cohorte"), None).unwrap();
    let mut expected = words(&["cohorte"]);
    expected.extend(args);
    assert_eq!(built.argv(), expected);
    // A read: an inherited run id does not reach it.
    assert!(built
        .env_overrides()
        .contains(&("COHORTE_RUN_ID".into(), None)));
}

#[test]
fn on_windows_no_cmd_reads_the_path() {
    let install = Install::new("{}");
    let key = GroupKey::new(None, None);
    let args = diff_args("t-1", PATH, "/w/app");
    let built =
        path_command_from(&key, &args, &install.shim(), Some(install.node())).expect("installed");
    crate::cohorte::read::succeeded(built).unwrap();
    assert_eq!(install.argv(), diff_words("/w/app"));
    assert!(!install.went_through_cmd());
    // No `node`: nothing is started.
    assert!(path_command_from(&key, &args, &install.shim(), None).is_none());
    assert_eq!(install.sent(), 1);
}

#[test]
fn inside_wsl_the_path_goes_through_exec() {
    let root = "\\\\wsl$\\Ubuntu\\home\\u\\app";
    let args = diff_args("t-1", PATH, "/home/u/app");
    let argv = wsl_args(Kind::Read, "Ubuntu", None, &args);
    assert_eq!(argv[2], "--exec");
    assert!(argv.ends_with(&diff_words("/home/u/app")), "{argv:?}");
    let key = GroupKey::new(None, Some("Ubuntu"));
    let shim = std::env::temp_dir().join("npm").join("cohorte.cmd");
    let built = path_command_from(&key, &args, &shim, None).expect("a distro finds its own");
    assert_eq!(built.argv()[0], "wsl.exe");
    let found = Located {
        key,
        root: root.into(),
        ..located()
    };
    assert_eq!(root_argument(&found), "/home/u/app");
}

#[test]
fn a_listed_bidirectional_mark_is_asked_for_as_its_character() {
    let listed = changes_of(json!({"groups": [{"name": "g",
        "files": [file("a\u{202e}b\u{2066}\u{061c}.rs")]}]}));
    let path = listed["groups"][0]["files"][0]["path"].as_str().unwrap();
    assert_eq!(path, "a<U+202E>b<U+2066><U+061C>.rs");

    let fake = FakeCohorte::new("diff-bidi", "cat answer");
    fake.write("answer", DIFF);
    let commands = fake.commands();
    let build = |key: &GroupKey, args: &[String]| Some(commands(Kind::Read, key, args));
    let diff = diff_from(&located(), "t-1", path, &build).unwrap();
    assert_eq!(
        fake.read("args").trim(),
        "ticket diff t-1 a\u{202e}b\u{2066}\u{061c}.rs --json --project /w/app"
    );
    // The answer keeps the name it was asked for.
    assert_eq!(diff.path, path);
}

#[test]
fn a_path_too_long_once_marked_is_counted_and_not_shortened() {
    let long = format!("{}\u{202e}x", "p".repeat(998));
    assert_eq!(long.chars().count(), 1000);
    let changes = changes_of(json!({"groups": [{"name": "g",
        "files": [file("a"), file(&long)]}]}));
    let files = changes["groups"][0]["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(changes["more"], 1);
}

// ---------- the runs ----------

#[test]
fn the_list_is_read_from_ticket_show_detail() {
    let fake = FakeCohorte::new("more", "cat answer");
    fake.write("answer", DETAIL);
    let more = more_from(&located(), "t-1", &fake.commands(), WAIT).unwrap();
    assert_eq!(more.changes.unwrap().files, 5);
    assert_eq!(
        fake.read("args").trim(),
        "ticket show t-1 --detail --json --project /w/app"
    );
    assert_eq!(fake.read("run_id"), "unset");
}

#[test]
fn a_list_that_does_not_start_or_end_in_time_is_a_failed_read() {
    let failing = FakeCohorte::new("more-fail", "exit 1");
    let hanging = FakeCohorte::new("more-hang", "exec sleep 30");
    for (fake, limit) in [(failing, WAIT), (hanging, QUIET)] {
        let error = more_from(&located(), "t-1", &fake.commands(), limit).unwrap_err();
        assert_eq!(error.code, ErrorCode::CohorteReadFailed);
    }
}

#[test]
fn a_file_is_read_from_ticket_diff() {
    let fake = FakeCohorte::new("diff", "cat answer");
    fake.write("answer", DIFF);
    let commands = fake.commands();
    let build = |key: &GroupKey, args: &[String]| Some(commands(Kind::Read, key, args));
    let diff = diff_from(&located(), "t-1", "contract/cohorte-tickets.ts", &build).unwrap();
    assert_eq!(diff.lines.len(), 32);
    assert_eq!(
        fake.read("args").trim(),
        "ticket diff t-1 contract/cohorte-tickets.ts --json --project /w/app"
    );
    fake.write("answer", "{}");
    let error = diff_from(&located(), "t-1", "a", &build).unwrap_err();
    assert_eq!(error.code, ErrorCode::CohorteReadFailed);
}
