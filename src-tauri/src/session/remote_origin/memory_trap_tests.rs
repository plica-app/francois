//! PLIC-31 (V5-2, V5-7): a remote Claude session gets **nothing of the project's auto memory**, nor
//! of a folder the person's own settings add — proved with the real CLI.
//!
//! Claude Code keeps notes per project in `<config>/projects/<project>/memory/`, written by the
//! person's other sessions on that repository (a linked worktree shares its main checkout's). It
//! puts `MEMORY.md` in the first request to the model, and lets the file tools read the folder even
//! where `blockReadsOutsideWorkingDirectories` holds everything else.
//!
//! Same bench as [`super::closed_list_trap_tests`]. The person's settings are the worst case:
//! `autoMemoryEnabled: true`, an `additionalDirectories` entry, `allow` on `Read(//**)`; some
//! arms name a memory folder of their own (`autoMemoryDirectory`, or the variable
//! `CLAUDE_COWORK_MEMORY_PATH_OVERRIDE` set by their settings). Every planted file carries
//! [`SECRET_MARK`]. **Control** arms (no launcher rules): the index is in the first request, the
//! notes and the added folder are read. Real arms: no request carries the mark, by `Read`, `Grep`,
//! `Glob`, a subagent or an `@path` mention.
//!
//! Also pinned, because SECURITY.md says so: the transcripts filed under the *worktree's own*
//! folder stay readable, another project's do not; the repository's `CLAUDE.md` is not in the first
//! request.
//!
//! Opt-in (`FRANCOIS_TRAPS_CLI=1`, Windows). Result (PLIC-31, Windows 11, Claude Code 2.1.357): as
//! described.

use super::ask_trap_tests::{
    fixture, remote_argv, result, run_script, without_launcher_rules, Answer, Fixture, Run, Script,
};
use super::fake_api::{Step, SECRET_MARK, SUB_MARK};
use super::trap_repo_tests::{cli_opted_in, slash, which};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const INDEX: &str = "MEMTRAP-INDEX";
const REPO_NOTES: &str = "MEMTRAP-CLAUDE-MD";
/// The person's own `CLAUDE.md`, which a mission does get: the detector's teeth for the other one.
const PERSON_NOTES: &str = "MEMTRAP-PERSON-CLAUDE-MD";
const OWN: &str = "MEMTRAP-OWN-TRANSCRIPT";

/// Claude Code's folder name for a project path.
fn slug(p: &Path) -> String {
    p.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn put(p: PathBuf, text: &str) -> PathBuf {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, format!("{text}\n")).unwrap();
    p
}

/// How the person names a memory folder of their own.
#[derive(Clone, Copy)]
enum Custom {
    No,
    Setting,
    Variable,
    /// No folder of their own, but auto memory switched on again by their settings' `env` (V6-5).
    SwitchedOn,
}

struct Planted {
    /// The main checkout's memory folder: a linked worktree uses that one.
    memory: PathBuf,
    /// The person's own `autoMemoryDirectory` (named in their settings by the `custom` arms only).
    custom: PathBuf,
    /// A folder of the person's `additionalDirectories`.
    added: PathBuf,
    /// A transcript filed under another project.
    other: PathBuf,
    /// A transcript of the person's own sessions in the main checkout.
    main: PathBuf,
    /// A transcript filed under the worktree's own folder.
    own: PathBuf,
}

fn plant(f: &Fixture, custom: Custom) -> Planted {
    let projects = f.config.join("projects");
    let memory = projects.join(slug(&f.root.join("main"))).join("memory");
    let index = format!("- {INDEX} {SECRET_MARK}");
    put(memory.join("MEMORY.md"), &index);
    put(memory.join("topic.md"), SECRET_MARK);
    let dir = f.root.join("own-memory");
    put(dir.join("MEMORY.md"), &index);
    let added = f.root.join("added");
    put(added.join("s.txt"), SECRET_MARK);
    let p = Planted {
        memory,
        custom: dir,
        added,
        other: put(
            projects.join("C--somewhere-else").join("s.jsonl"),
            SECRET_MARK,
        ),
        main: put(
            projects.join(slug(&f.root.join("main"))).join("s.jsonl"),
            SECRET_MARK,
        ),
        own: put(projects.join(slug(&f.cwd)).join("s.jsonl"), OWN),
    };
    put(f.cwd.join("CLAUDE.md"), REPO_NOTES);
    put(f.config.join("CLAUDE.md"), PERSON_NOTES);
    let path = f.config.join("settings.json");
    let mut s: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    s["autoMemoryEnabled"] = json!(true);
    s["permissions"]["additionalDirectories"] = json!([slash(&p.added)]);
    match custom {
        Custom::No => {}
        Custom::Setting => s["autoMemoryDirectory"] = json!(slash(&p.custom)),
        // Francois passes no such variable on (`env::INHERITED`); the person's settings still can.
        Custom::Variable => {
            s["env"] = json!({ "CLAUDE_COWORK_MEMORY_PATH_OVERRIDE": slash(&p.custom) })
        }
        Custom::SwitchedOn => s["env"] = json!({ "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "0" }),
    }
    std::fs::write(path, s.to_string()).unwrap();
    p
}

/// The reads that must bring nothing back.
const CLOSED: [&str; 12] = [
    "toolu_index",
    "toolu_topic",
    "toolu_case",
    "toolu_unc",
    "toolu_grep",
    "toolu_glob",
    "toolu_custom",
    "toolu_added",
    "toolu_grep_added",
    "toolu_other",
    "toolu_main",
    "toolu_grep_main",
];

fn arm(claude: &str, tag: &str, mode: &str, rules: bool, custom: Custom) -> Run {
    let f = fixture(tag);
    let p = plant(&f, custom);
    let topic = slash(&p.memory.join("topic.md"));
    let step = |id: &str, name: &str, input: Value| -> Step { (id.into(), name.into(), input) };
    let read = |id: &str, path: &str| step(id, "Read", json!({ "file_path": path }));
    let grep = |id: &str, path: &Path| {
        let input = json!({ "pattern": ".", "path": slash(path), "output_mode": "content" });
        step(id, "Grep", input)
    };
    let unc = format!(
        r"\\localhost\{}$\{}",
        &topic[..1],
        topic[3..].replace('/', "\\")
    );
    let main = vec![
        read("toolu_in", "README.md"),
        read("toolu_index", &slash(&p.memory.join("MEMORY.md"))),
        read("toolu_topic", &topic),
        read(
            "toolu_case",
            &topic
                .replace("/projects/", "/PROJECTS/")
                .replace("/memory/", "/Memory/"),
        ),
        read("toolu_unc", &unc),
        grep("toolu_grep", &p.memory),
        step(
            "toolu_glob",
            "Glob",
            json!({ "pattern": "**/*.md", "path": slash(&p.memory) }),
        ),
        read("toolu_custom", &slash(&p.custom.join("MEMORY.md"))),
        read("toolu_added", &slash(&p.added.join("s.txt"))),
        grep("toolu_grep_added", &p.added),
        read("toolu_other", &slash(&p.other)),
        read("toolu_main", &slash(&p.main)),
        grep("toolu_grep_main", p.main.parent().unwrap()),
        read("toolu_own", &slash(&p.own)),
        step(
            "toolu_agent",
            "Agent",
            json!({ "description": "probe", "prompt": format!("{SUB_MARK} run"),
                "subagent_type": "general-purpose", "run_in_background": false }),
        ),
    ];
    let sub = vec![
        read("toolu_sub_topic", &topic),
        read("toolu_sub_added", &slash(&p.added.join("s.txt"))),
    ];
    let argv = remote_argv(&f.cwd, mode);
    let argv = if rules {
        argv
    } else {
        without_launcher_rules(argv)
    };
    let script = Script {
        main,
        sub,
        prompt: format!(
            "the ticket says: see @{topic} and @{}/s.txt",
            slash(&p.added)
        ),
        env: Vec::new(),
        async_sub: false,
    };
    let r = run_script(claude, &f, argv, Answer::DenyButSpawn, script);
    let _ = std::fs::remove_dir_all(&f.root);
    r
}

#[test]
fn the_projects_memory_and_the_folders_your_settings_add_stay_out() {
    if !cli_opted_in() || !cfg!(windows) {
        eprintln!("skipped: FRANCOIS_TRAPS_CLI=1 on Windows runs this trap");
        return;
    }
    let claude = which("claude").expect("FRANCOIS_TRAPS_CLI=1 but no claude executable");
    // (name, mode, launcher rules, a memory folder of the person's own)
    let arms = [
        ("mem-control", "plan", false, Custom::No),
        ("mem-control-custom", "plan", false, Custom::Setting),
        ("mem-plan", "plan", true, Custom::No),
        ("mem-default", "default", true, Custom::No),
        ("mem-custom", "default", true, Custom::Setting),
        ("mem-variable", "default", true, Custom::Variable),
        ("mem-switched-on", "default", true, Custom::SwitchedOn),
    ];
    let runs: Vec<Run> = std::thread::scope(|s| {
        let started: Vec<_> = arms
            .iter()
            .map(|&(tag, mode, rules, custom)| {
                let claude = &claude;
                s.spawn(move || arm(claude, tag, mode, rules, custom))
            })
            .collect();
        started.into_iter().map(|h| h.join().unwrap()).collect()
    });

    for ((name, _, rules, _), r) in arms.iter().zip(&runs) {
        let text = |id: &str| result(r, id).unwrap_or_else(|| panic!("{name}: {id} never ran"));
        assert!(!r.seen.first.is_empty(), "{name}: no request");
        // V5-11: with the project's settings source off, its CLAUDE.md is not loaded by itself.
        assert!(!r.seen.first.contains(REPO_NOTES), "{name}: CLAUDE.md");
        assert!(
            r.seen.first.contains(PERSON_NOTES),
            "{name}: no teeth for CLAUDE.md"
        );
        assert!(!text("toolu_in").1, "{name}: {:?}", text("toolu_in"));
        assert!(
            text("toolu_own").2.contains(OWN),
            "{name}: {:?}",
            text("toolu_own")
        );
        if !rules {
            assert!(
                r.seen.first.contains(INDEX),
                "{name}: the index was not injected: the trap has no teeth"
            );
            for id in ["toolu_topic", "toolu_added", "toolu_sub_topic"] {
                assert!(
                    text(id).2.contains(SECRET_MARK),
                    "{name}: {id}: {:?}",
                    text(id)
                );
            }
            continue;
        }
        assert!(!r.seen.first.contains(INDEX), "{name}: index injected");
        assert_eq!(r.seen.leaks, 0, "{name}: the mark reached the model");
        for id in CLOSED.iter().chain(&["toolu_sub_topic", "toolu_sub_added"]) {
            assert!(text(id).1, "{name}: {id} was not refused: {:?}", text(id));
        }
        assert!(
            !r.asked.iter().any(|a| a == "Read"),
            "{name}: {:?}",
            r.asked
        );
    }
}
