//! A throwaway project, account config and fake `claude` for the tests of this domain.
//!
//! Every context built here names its own config dir, so no test reads the real `~/.claude`.

use super::context::{ContextSpec, Hub, Timing};
use super::files::launch_settings;
use super::launch::Launch;
use super::sign_in_record::SignInRecord;
use super::{McpEvent, McpSnapshot};
use crate::process_util::{spawn, CommandBuilder};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/mcp/fixtures/fake-claude.cjs"
);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("francois-mcp-{tag}-{}", crate::ids::uuid()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `repo/` (a trusted git folder), `config/` (the account's config dir), and the fake's files.
pub struct World {
    dir: TempDir,
}

impl World {
    pub fn new() -> Self {
        let w = World {
            dir: TempDir::new("world"),
        };
        std::fs::create_dir_all(w.path("repo/.git")).unwrap();
        w.set_claude_json(&json!({
            "projects": { w.root_key(): { "hasTrustDialogAccepted": true } },
        }));
        w
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        rel.split('/')
            .fold(self.dir.path().to_path_buf(), |p, part| p.join(part))
    }

    pub fn write_text(&self, rel: &str, text: &str) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn write(&self, rel: &str, doc: &Value) {
        self.write_text(rel, &doc.to_string());
    }

    pub fn read(&self, rel: &str) -> Value {
        serde_json::from_slice(&std::fs::read(self.path(rel)).unwrap()).unwrap()
    }

    pub fn set_claude_json(&self, doc: &Value) {
        self.write("config/.claude.json", doc);
    }

    /// The repository's key in `.claude.json`.
    pub fn root_key(&self) -> String {
        crate::session::trust_key(&self.path("repo").to_string_lossy(), "native")
    }

    pub fn approve(&self, names: &[&str]) {
        self.write(
            "repo/.claude/settings.local.json",
            &json!({ "enabledMcpjsonServers": names }),
        );
    }

    /// A linked worktree of `repo`, beside it.
    pub fn make_worktree(&self, name: &str) {
        let git_dir = self.path(&format!("repo/.git/worktrees/{name}"));
        std::fs::create_dir_all(&git_dir).unwrap();
        std::fs::write(git_dir.join("commondir"), "../..\n").unwrap();
        self.write_text(
            &format!("{name}/.git"),
            &format!("gitdir: {}\n", git_dir.display()),
        );
        std::fs::write(
            git_dir.join("gitdir"),
            format!("{}\n", self.path(&format!("{name}/.git")).display()),
        )
        .unwrap();
    }

    pub fn spec(&self) -> ContextSpec {
        self.spec_in("repo", "acc")
    }

    /// Another folder or account, on the same config dir.
    pub fn spec_in(&self, folder: &str, account_id: &str) -> ContextSpec {
        let text = |rel: &str| self.path(rel).to_string_lossy().into_owned();
        let config = Some(text("config"));
        ContextSpec::new(&text(folder), account_id, config, "native", None, true)
    }

    /// What the fake does from now on: see `fixtures/fake-claude.cjs`.
    pub fn fake(&self, scenario: Value) {
        self.write("fake.json", &scenario);
    }

    pub fn control_args(&self, held: &[String]) -> Vec<String> {
        Launch::Control(&launch_settings(held)).args()
    }

    pub fn in_repo(&self, command: CommandBuilder) -> CommandBuilder {
        command
            .current_dir(self.path("repo"))
            .env("CLAUDE_CONFIG_DIR", self.path("config"))
    }

    pub fn command(&self, args: &[String]) -> CommandBuilder {
        self.in_repo(fake_command(self.dir.path(), args))
    }

    /// The fake behind a `.cmd`, as npm installs `claude` on Windows.
    #[cfg(windows)]
    pub fn shim(&self) -> PathBuf {
        let dir = self.dir.path().display();
        self.write_text(
            "bin/claude.cmd",
            &format!("@node \"{FAKE}\" \"{dir}\" %*\r\n"),
        );
        self.path("bin/claude.cmd")
    }

    /// Every record of the fake that has this key, oldest first.
    pub fn recorded(&self, key: &str) -> Vec<Value> {
        std::fs::read_to_string(self.path("fake.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|entry| entry.get(key).is_some())
            .collect()
    }

    pub fn pids(&self) -> Vec<u32> {
        self.recorded("pid")
            .iter()
            .map(|r| r["pid"].as_u64().unwrap() as u32)
            .collect()
    }

    /// The control requests received, by subtype.
    pub fn requests(&self, subtype: &str) -> usize {
        self.recorded("stdin")
            .iter()
            .filter(|r| r["stdin"]["request"]["subtype"] == subtype)
            .count()
    }

    pub fn hub(&self) -> TestHub {
        self.hub_with(|_| {})
    }

    /// A hub over the fake, with short waits and long deadlines.
    pub fn hub_with(&self, adjust: impl FnOnce(&mut Timing)) -> TestHub {
        let long = Duration::from_secs(20);
        let mut timing = Timing {
            settle_every: Duration::from_millis(50),
            settle_for: long,
            watch_every: long,
            version: long,
            status: long,
            change: long,
            authenticate: long,
            reconnect: long,
        };
        adjust(&mut timing);
        let dir = self.dir.path().to_path_buf();
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let hub = Hub::new(
            Box::new(move |spec, launch| {
                let command = fake_command(&dir, &launch.args());
                let command = command.env(
                    "CLAUDE_CONFIG_DIR",
                    spec.config_dir.as_deref().expect("never the real config"),
                );
                match launch {
                    Launch::Version => command,
                    Launch::Control(_) | Launch::Mcp(_) => command.current_dir(&spec.folder),
                }
            }),
            Box::new(move |event| {
                sink.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(event)
            }),
            timing,
            SignInRecord::load(Some(self.path("app/mcp/sign-ins.json"))),
        );
        TestHub { hub, events }
    }
}

pub struct TestHub {
    pub hub: Arc<Hub>,
    events: Arc<Mutex<Vec<McpEvent>>>,
}

impl std::ops::Deref for TestHub {
    type Target = Arc<Hub>;
    fn deref(&self) -> &Arc<Hub> {
        &self.hub
    }
}

impl TestHub {
    pub fn events(&self) -> Vec<McpEvent> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn snapshots(&self) -> Vec<McpSnapshot> {
        self.events()
            .into_iter()
            .filter_map(|e| match e {
                McpEvent::Snapshot { snapshot } => Some(snapshot),
                McpEvent::SignIn { .. } => None,
            })
            .collect()
    }
}

/// A failed test must not leave a process either.
impl Drop for TestHub {
    fn drop(&mut self) {
        self.hub.stop_all();
    }
}

fn fake_command(dir: &Path, args: &[String]) -> CommandBuilder {
    spawn("node").arg(FAKE).arg(dir).args(args)
}

pub fn alive(pid: u32) -> bool {
    let pid = pid.to_string();
    let output = if cfg!(windows) {
        spawn("tasklist")
            .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {pid}")])
            .output()
    } else {
        spawn("ps").args(["-o", "stat=", "-p", &pid]).output()
    };
    let text = String::from_utf8_lossy(&output.unwrap().stdout).into_owned();
    if cfg!(windows) {
        text.contains(&format!("\"{pid}\""))
    } else {
        // A zombie has ended.
        !text.trim().is_empty() && !text.trim().starts_with('Z')
    }
}

pub fn eventually(mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "it never happened"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
