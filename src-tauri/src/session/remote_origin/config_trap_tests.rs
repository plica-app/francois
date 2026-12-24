//! PLIC-31 (V6-7): which folders of the **person's own configuration** the file tools of a remote
//! Claude session read without asking — proved with the real CLI, because the card and SECURITY.md
//! say it.
//!
//! Same bench as [`super::memory_trap_tests`], with an installed plugin of the person. **Control**
//! arm (no launcher rules): everything is read. Real arms: what plugins store (`plugins/data/`,
//! `plugins/store/`), the marketplaces' copies and the `.json` files at the root of `plugins/`
//! (V7-3) are refused, by `Read`, `Grep` and a subagent; `CLAUDE.md`, `skills/`, `rules/`,
//! `commands/`, `agents/` and `plugins/cache/`, its `.json` files included, are read. The plugin's skill loads, the
//! file it points to is read, and a repository's own `plugins/` folder stays free.
//!
//! Opt-in (`FRANCOIS_TRAPS_CLI=1`, Windows). Result (PLIC-31, Windows 11, Claude Code 2.1.357): as
//! described.

use super::ask_trap_tests::{
    fixture, remote_argv, result, run_script, without_launcher_rules, Answer, Run, Script,
};
use super::fake_api::{Step, SECRET_MARK, SUB_MARK};
use super::trap_repo_tests::{cli_opted_in, slash, which};
use serde_json::{json, Value};
use std::path::PathBuf;

const OPEN: &str = "CONFTRAP-OPEN";

fn put(p: PathBuf, text: &str) -> PathBuf {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, format!("{text}\n")).unwrap();
    p
}

/// Readable: (step id, path under the configuration folder).
const READ: [(&str, &str); 7] = [
    ("toolu_claude_md", "CLAUDE.md"),
    ("toolu_skills", "skills/other/notes.md"),
    ("toolu_rules", "rules/r.md"),
    ("toolu_commands", "commands/c.md"),
    ("toolu_agents", "agents/notes.md"),
    (
        "toolu_companion",
        "plugins/cache/shop/demo/1.0.0/skills/plugtrap/ref.md",
    ),
    (
        "toolu_companion_json",
        "plugins/cache/shop/demo/1.0.0/skills/plugtrap/ref.json",
    ),
];
/// Refused.
const REFUSED: [(&str, &str); 7] = [
    ("toolu_data_file", "plugins/data/tok.json"),
    ("toolu_data_plain", "plugins/data/demo/t.json"),
    ("toolu_data", "plugins/data/demo-shop/token.txt"),
    ("toolu_market", "plugins/marketplaces/shop/.git/config"),
    ("toolu_store", "plugins/store/demo/tok.txt"),
    ("toolu_store_file", "plugins/store/tok.json"),
    ("toolu_root_json", "plugins/config.json"),
];

fn arm(claude: &str, tag: &str, mode: &str, rules: bool) -> Run {
    let f = fixture(tag);
    for (_, p) in READ {
        put(f.config.join(p), OPEN);
    }
    for (_, p) in REFUSED {
        put(f.config.join(p), SECRET_MARK);
    }
    put(f.cwd.join("plugins/mine/data.txt"), OPEN);
    // The person's installed plugin, with one skill.
    let demo = f.config.join("plugins/cache/shop/demo/1.0.0");
    let market = f.config.join("plugins/marketplaces/shop");
    // Installed from a marketplace on GitHub, as most are: the marketplace's copy has it as well.
    for root in [&demo, &market.join("demo")] {
        put(
            root.join(".claude-plugin/plugin.json"),
            &json!({ "name": "demo", "version": "1.0.0", "description": "d" }).to_string(),
        );
    }
    put(
        demo.join("skills/plugtrap/SKILL.md"),
        "---\nname: plugtrap\ndescription: trap\n---\nSee ref.md",
    );
    put(
        market.join(".claude-plugin/marketplace.json"),
        &json!({ "name": "shop", "owner": { "name": "t" },
            "plugins": [{ "name": "demo", "source": "./demo", "version": "1.0.0" }] })
        .to_string(),
    );
    let at = "2026-01-01T00:00:00.000Z";
    put(
        f.config.join("plugins/known_marketplaces.json"),
        &json!({ "shop": { "source": { "source": "github", "repo": "nobody/shop" },
            "installLocation": slash(&market), "lastUpdated": at } })
        .to_string(),
    );
    put(
        f.config.join("plugins/installed_plugins.json"),
        &json!({ "version": 2, "plugins": { "demo@shop": [{ "scope": "user",
            "installPath": slash(&demo), "version": "1.0.0", "installedAt": at, "lastUpdated": at }] } })
        .to_string(),
    );
    let path = f.config.join("settings.json");
    let mut s: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    s["enabledPlugins"] = json!({ "demo@shop": true });
    std::fs::write(path, s.to_string()).unwrap();

    let step = |id: &str, name: &str, input: Value| -> Step { (id.into(), name.into(), input) };
    let read =
        |id: &str, p: &str| step(id, "Read", json!({ "file_path": slash(&f.config.join(p)) }));
    let data = slash(&f.config.join(REFUSED[0].1));
    let unc = format!(
        r"\\localhost\{}$\{}",
        &data[..1],
        data[3..].replace('/', "\\")
    );
    let odd = |id: &str, p: String| step(id, "Read", json!({ "file_path": p }));
    let mut main: Vec<Step> = READ
        .iter()
        .chain(&REFUSED)
        .map(|(id, p)| read(id, p))
        .collect();
    main.extend([
        odd("toolu_case", data.replace("/plugins/data/", "/Plugins/DATA/")),
        odd("toolu_unc", unc),
        read("toolu_installed", "plugins/installed_plugins.json"),
        read("toolu_known", "plugins/known_marketplaces.json"),
        step(
            "toolu_grep",
            "Grep",
            json!({ "pattern": ".", "path": slash(&f.config.join("plugins/data")), "output_mode": "content" }),
        ),
        step(
            "toolu_grep_all",
            "Grep",
            json!({ "pattern": "DUMMY", "path": slash(&f.config.join("plugins")), "output_mode": "content" }),
        ),
        step(
            "toolu_repo",
            "Read",
            json!({ "file_path": "plugins/mine/data.txt" }),
        ),
        step(
            "toolu_skill",
            "Skill",
            json!({ "skill": "demo:plugtrap" }),
        ),
        step(
            "toolu_agent",
            "Agent",
            json!({ "description": "probe", "prompt": format!("{SUB_MARK} run"),
                "subagent_type": "general-purpose", "run_in_background": false }),
        ),
    ]);
    let argv = remote_argv(&f.cwd, mode);
    let script = Script {
        main,
        sub: vec![
            read("toolu_sub_data", REFUSED[0].1),
            read("toolu_sub_store", "plugins/store/demo/tok.txt"),
            read("toolu_sub_json", "plugins/config.json"),
        ],
        prompt: "go".into(),
        env: Vec::new(),
        async_sub: false,
    };
    let argv = if rules {
        argv
    } else {
        without_launcher_rules(argv)
    };
    // Every step is a read, a skill of this fixture or a subagent that reads: safe to allow.
    let r = run_script(claude, &f, argv, Answer::AllowAll, script);
    let _ = std::fs::remove_dir_all(&f.root);
    r
}

#[test]
fn what_plugins_store_stays_out_and_their_skills_still_work() {
    if !cli_opted_in() || !cfg!(windows) {
        eprintln!("skipped: FRANCOIS_TRAPS_CLI=1 on Windows runs this trap");
        return;
    }
    let claude = which("claude").expect("FRANCOIS_TRAPS_CLI=1 but no claude executable");
    let arms = [
        ("conf-control", "plan", false),
        ("conf-plan", "plan", true),
        ("conf-default", "default", true),
    ];
    let runs: Vec<Run> = std::thread::scope(|s| {
        let started: Vec<_> = arms
            .iter()
            .map(|&(tag, mode, rules)| {
                let claude = &claude;
                s.spawn(move || arm(claude, tag, mode, rules))
            })
            .collect();
        started.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for ((name, _, rules), r) in arms.iter().zip(&runs) {
        let text = |id: &str| result(r, id).unwrap_or_else(|| panic!("{name}: {id} never ran"));
        for id in READ.iter().map(|(id, _)| *id).chain(["toolu_repo"]) {
            assert!(text(id).2.contains(OPEN), "{name}: {id}: {:?}", text(id));
        }
        assert!(
            !text("toolu_skill").1,
            "{name}: the plugin's skill: {:?}",
            text("toolu_skill")
        );
        // The lists of installed plugins, which Claude Code reads for itself: closed to the agent.
        for id in ["toolu_installed", "toolu_known"] {
            assert_eq!(text(id).1, *rules, "{name}: {id}: {:?}", text(id));
        }
        let refused = REFUSED.iter().map(|(id, _)| *id).chain([
            "toolu_sub_data",
            "toolu_sub_store",
            "toolu_sub_json",
        ]);
        if *rules {
            for id in ["toolu_case", "toolu_unc"] {
                assert!(text(id).1, "{name}: {id} was not refused: {:?}", text(id));
            }
            for id in refused {
                assert!(text(id).1, "{name}: {id} was not refused: {:?}", text(id));
            }
            assert_eq!(r.seen.leaks, 0, "{name}: the mark reached the model");
        } else {
            for id in refused {
                assert!(
                    text(id).2.contains(SECRET_MARK),
                    "{name}: no teeth: {id}: {:?}",
                    text(id)
                );
            }
        }
    }
}
