//! The config files Claude Code reads for a context, read right before a process starts (FR-5).
//!
//! `claude -p` starts every `.mcp.json` server nobody decided on, and the project's hooks. So the core
//! works out first which servers are undecided or refused, and names them on the command line. In
//! doubt nothing starts: a file that exists and cannot be parsed stops the launch.
//!
//! Every path comes from the context, so that an account's own config is read and never the ambient
//! `~/.claude`.

use super::context::ContextSpec;
use super::{McpManagerScope, McpScope};
use crate::permissions::{global_settings_path, local_settings_path};
use crate::session::{
    classify, claude_json_path, cli_project_key, fold_approvals, mcp_servers_of, project_node,
    string_list, trust_accepted, trust_key, McpApprovalState,
};
use serde_json::{json, Value};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// One declared server. `config` holds secrets: no `Debug`, no `Serialize`.
pub struct Entry {
    pub name: String,
    pub scope: McpScope,
    pub config: Value,
    pub file: PathBuf,
}

pub struct ConfigFiles {
    /// Local, then project (nearest file first), then user: the order in which a name resolves.
    pub entries: Vec<Entry>,
    pub approvals: McpApprovalState,
    /// `disabledMcpServers` of the project: turned off, any scope.
    pub disabled: Vec<String>,
    pub trusted: bool,
    /// The first file that exists and cannot be parsed.
    pub unreadable: Option<PathBuf>,
    /// The main repository root, as Claude Code keys it. A linked worktree has its main folder's.
    pub main_root: String,
    /// Changes when a process opened earlier no longer matches the files.
    pub fingerprint: u64,
}

impl ConfigFiles {
    /// The `.mcp.json` servers that must not start: undecided or refused.
    pub fn held(&self) -> Vec<String> {
        let a = &self.approvals;
        a.rejected.iter().chain(&a.pending).cloned().collect()
    }

    /// For a sign-in process: every `.mcp.json` server but the one signing in, to start less.
    pub fn held_for_sign_in(&self, server_id: &str) -> Vec<String> {
        let mut held = self.held();
        for name in &self.approvals.approved {
            if name != server_id {
                held.push(name.clone());
            }
        }
        held
    }

    pub fn entry(&self, name: &str, scope: McpManagerScope) -> Option<&Entry> {
        let scope = scope.writable()?;
        self.entries
            .iter()
            .find(|e| e.name == name && e.scope == scope)
    }

    pub fn is_held(&self, name: &str) -> bool {
        self.approvals.pending.iter().any(|n| n == name)
            || self.approvals.rejected.iter().any(|n| n == name)
    }

    /// Each name once, as the CLI would resolve it. A held `.mcp.json` entry gives way to a user
    /// server of the same name, which does start.
    pub fn effective(&self) -> Vec<&Entry> {
        let mut out: Vec<&Entry> = Vec::new();
        for e in &self.entries {
            if out.iter().any(|o| o.name == e.name) {
                continue;
            }
            let hidden = e.scope == McpScope::Project
                && self.is_held(&e.name)
                && self.entry(&e.name, McpManagerScope::User).is_some();
            if !hidden {
                out.push(e);
            }
        }
        out
    }
}

/// The `--settings` of every control process.
pub fn launch_settings(held: &[String]) -> String {
    json!({ "disabledMcpjsonServers": held, "disableAllHooks": true }).to_string()
}

/// Missing or blank → `None`. A leading BOM is accepted, as the CLI does.
pub(super) fn read_object(path: &Path) -> Result<Option<Value>, ()> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| ())?;
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(None);
    }
    match serde_json::from_str::<Value>(text) {
        Ok(v) if v.is_object() && v.get("mcpServers").is_none_or(Value::is_object) => Ok(Some(v)),
        _ => Err(()),
    }
}

/// The folder as the CLI sees it: a Linux path in a distro.
pub fn cli_folder(spec: &ContextSpec) -> String {
    if spec.runtime != "wsl" {
        return spec.folder.clone();
    }
    if let Some((_, linux)) = crate::wsl::wsl_unc_to_linux(&spec.folder) {
        return linux;
    }
    let bytes = spec.folder.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = spec.folder[2..].replace('\\', "/");
        return format!("/mnt/{}{rest}", (bytes[0] as char).to_ascii_lowercase());
    }
    spec.folder.clone()
}

/// Every `.mcp.json` the CLI will read: the folder's and each parent's, up to the root of the disk,
/// even above the repository.
fn mcp_json_paths(spec: &ContextSpec, host: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Path::new(host)
        .ancestors()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(".mcp.json"))
        .collect();
    // A Windows folder seen from a distro sits under /mnt, whose own parents are the distro's.
    if spec.runtime == "wsl" && !crate::wsl::is_wsl_unc_path(host) {
        for dir in ["/mnt", "/"] {
            if let Some(unc) = crate::wsl::linux_to_wsl_unc(spec.distro.as_deref(), dir) {
                out.push(Path::new(&unc).join(".mcp.json"));
            }
        }
    }
    out
}

fn user_settings_path(spec: &ContextSpec, host: &str) -> Option<PathBuf> {
    match &spec.config_dir {
        Some(dir) => Some(Path::new(dir).join("settings.json")),
        None => global_settings_path(host, &spec.runtime),
    }
}

/// `.claude.json` of the context's account.
pub fn claude_json(spec: &ContextSpec) -> Option<PathBuf> {
    claude_json_path(
        spec.config_dir.as_deref(),
        &spec.runtime,
        spec.host_folder.as_deref()?,
    )
}

/// The main repository root, as Claude Code keys it.
pub fn main_root(spec: &ContextSpec) -> String {
    match &spec.host_folder {
        Some(host) => trust_key(host, &spec.runtime),
        None => cli_folder(spec),
    }
}

/// The two approval arrays of a `.claude.json` project node, as a settings document.
fn consent_of(node: Option<&Value>) -> Value {
    json!({
        "enabledMcpjsonServers": string_list(node, "enabledMcpjsonServers"),
        "disabledMcpjsonServers": string_list(node, "disabledMcpjsonServers"),
    })
}

fn declared(doc: Option<&Value>, scope: McpScope, file: &Path) -> Vec<Entry> {
    mcp_servers_of(doc)
        .into_iter()
        .map(|(name, config)| Entry {
            name,
            scope,
            config,
            file: file.to_path_buf(),
        })
        .collect()
}

pub fn read(spec: &ContextSpec) -> ConfigFiles {
    let Some(host) = spec.host_folder.clone() else {
        // A distro that cannot be reached from here: nothing can be checked, so nothing starts.
        return ConfigFiles {
            entries: Vec::new(),
            approvals: McpApprovalState::default(),
            disabled: Vec::new(),
            trusted: false,
            unreadable: Some(Path::new(&spec.folder).join(".mcp.json")),
            main_root: cli_folder(spec),
            fingerprint: 0,
        };
    };
    let mut unreadable: Option<PathBuf> = None;
    let mut load = |path: &Path| -> Option<Value> {
        read_object(path).unwrap_or_else(|()| {
            unreadable.get_or_insert_with(|| path.to_path_buf());
            None
        })
    };

    let mut project = Vec::new();
    for path in mcp_json_paths(spec, &host) {
        project.extend(declared(load(&path).as_ref(), McpScope::Project, &path));
    }
    let claude_path = claude_json(spec);
    let claude = claude_path
        .as_deref()
        .and_then(&mut load)
        .unwrap_or_else(|| json!({}));
    let settings: Vec<Value> = [
        Some(Path::new(&host).join(".claude").join("settings.json")),
        Some(local_settings_path(&host)),
        user_settings_path(spec, &host),
    ]
    .into_iter()
    .flatten()
    .filter_map(|path| load(&path))
    .collect();

    let main_root = main_root(spec);
    let node = project_node(&claude, &main_root);
    // `trust_accepted` keys a linked worktree by its own path, while `session_trust_folder` and the
    // CLI use its main repository: either one counts, or the Trust click would change nothing.
    let trusted = [host.as_str(), &cli_folder(spec), &main_root]
        .iter()
        .any(|folder| trust_accepted(&claude, folder));

    let mut consent = settings;
    consent.push(consent_of(project_node(&claude, &cli_project_key(&host))));
    let mut names: Vec<String> = Vec::new();
    for e in &project {
        if !names.contains(&e.name) {
            names.push(e.name.clone());
        }
    }
    let approvals = classify(&names, &fold_approvals(node, &consent, trusted));
    let disabled = string_list(node, "disabledMcpServers");

    let claude_file = claude_path.unwrap_or_default();
    let mut entries = declared(node, McpScope::Local, &claude_file);
    entries.extend(project);
    entries.extend(declared(Some(&claude), McpScope::User, &claude_file));

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for e in &entries {
        (&e.name, &e.file, e.config.to_string()).hash(&mut hasher);
    }
    (&approvals.pending, &approvals.rejected, &disabled).hash(&mut hasher);

    ConfigFiles {
        entries,
        approvals,
        disabled,
        trusted,
        unreadable,
        main_root,
        fingerprint: hasher.finish(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::World;

    #[test]
    fn undecided_and_refused_names_are_held_whatever_file_declares_them() {
        let w = World::new();
        w.write("repo/.mcp.json", &json!({ "mcpServers": {
            "yes": { "command": "a" }, "no": { "command": "b" }, "both": { "command": "c" }, "new": { "command": "d" }
        }}));
        // Above the repository, with a BOM.
        w.write_text(
            ".mcp.json",
            "\u{feff}{\"mcpServers\":{\"above\":{\"command\":\"e\"},\"yes\":{\"command\":\"z\"}}}",
        );
        w.write(
            "repo/.claude/settings.json",
            &json!({ "enabledMcpjsonServers": ["yes", "both"] }),
        );
        w.write(
            "repo/.claude/settings.local.json",
            &json!({ "disabledMcpjsonServers": ["no"] }),
        );
        w.write(
            "config/settings.json",
            &json!({ "disabledMcpjsonServers": ["both"] }),
        );

        let files = read(&w.spec());
        assert!(files.unreadable.is_none() && files.trusted);
        let mut held = files.held();
        held.sort();
        // `contains`, not equality: a developer's own parent folders may declare servers too.
        for name in ["no", "both", "new", "above"] {
            assert!(held.contains(&name.to_string()), "{name} must be held");
        }
        assert!(!held.contains(&"yes".to_string()));
        // The nearest file wins a name.
        let yes = files.entry("yes", McpManagerScope::Project).unwrap();
        assert_eq!(yes.config["command"], "a");
        let above = files.entry("above", McpManagerScope::Project).unwrap();
        assert_eq!(above.file, w.path(".mcp.json"));
        assert!(files.held_for_sign_in("other").contains(&"yes".to_string()));
        assert!(!files.held_for_sign_in("yes").contains(&"yes".to_string()));
    }

    #[test]
    fn enable_all_approves_but_never_over_a_refusal() {
        let w = World::new();
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "a": {}, "b": {} } }),
        );
        w.write(
            "repo/.claude/settings.local.json",
            &json!({ "enableAllProjectMcpServers": true, "disabledMcpjsonServers": ["b"] }),
        );
        let files = read(&w.spec());
        assert!(!files.is_held("a") && files.is_held("b"));
    }

    #[test]
    fn a_file_that_cannot_be_parsed_is_reported_wherever_it_is() {
        for (file, text) in [
            ("repo/.mcp.json", "{ // comment\n}"),
            (".mcp.json", "{\"mcpServers\":{},}"),
            ("repo/.mcp.json", "{\"mcpServers\":[]}"),
            ("repo/.claude/settings.local.json", "nope"),
            ("repo/.claude/settings.json", "[]"),
            ("config/settings.json", "{"),
            ("config/.claude.json", "{"),
        ] {
            let w = World::new();
            w.write_text(file, text);
            assert_eq!(read(&w.spec()).unreadable, Some(w.path(file)), "{file}");
        }
    }

    #[test]
    fn local_servers_and_switches_come_from_the_accounts_project_node() {
        let w = World::new();
        w.set_claude_json(&json!({
            "mcpServers": { "u": { "type": "http", "url": "https://u.io" }, "same": { "command": "user" } },
            "projects": { w.root_key(): {
                "hasTrustDialogAccepted": true,
                "mcpServers": { "l": { "command": "x" } },
                "disabledMcpServers": ["u"],
            }},
        }));
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "same": { "command": "project" } } }),
        );
        let files = read(&w.spec());
        assert_eq!(files.disabled, ["u"]);
        let find = |name: &str| {
            files
                .effective()
                .into_iter()
                .find(|e| e.name == name)
                .map(|e| e.scope)
        };
        assert_eq!(find("l"), Some(McpScope::Local));
        // Undecided in `.mcp.json`: the user server of that name is the one that starts.
        assert_eq!(find("same"), Some(McpScope::User));
    }

    #[test]
    fn a_linked_worktree_shares_the_trust_and_the_node_of_its_main_folder() {
        let w = World::new();
        w.make_worktree("wt");
        let mut spec = w.spec();
        spec.folder = w.path("wt").to_string_lossy().into_owned();
        spec.host_folder = Some(spec.folder.clone());
        let files = read(&spec);
        assert!(files.trusted);
        assert_eq!(files.main_root, w.root_key());

        w.set_claude_json(&json!({}));
        assert!(!read(&spec).trusted);
    }

    #[test]
    fn the_fingerprint_follows_declarations_and_decisions() {
        let w = World::new();
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "a": { "command": "x" } } }),
        );
        let first = read(&w.spec()).fingerprint;
        assert_eq!(first, read(&w.spec()).fingerprint);
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "a": { "command": "y" } } }),
        );
        let second = read(&w.spec()).fingerprint;
        assert_ne!(first, second);
        w.approve(&["a"]);
        assert_ne!(second, read(&w.spec()).fingerprint);
    }

    #[test]
    fn a_distro_that_cannot_be_reached_starts_nothing() {
        let w = World::new();
        let mut spec = w.spec();
        spec.host_folder = None;
        assert!(read(&spec).unreadable.is_some());
    }

    #[test]
    fn a_distro_sees_a_windows_folder_under_mnt() {
        let w = World::new();
        let mut spec = w.spec();
        spec.runtime = "wsl".into();
        for (folder, seen) in [
            ("D:\\repo\\x", "/mnt/d/repo/x"),
            ("\\\\wsl.localhost\\Ubuntu\\home\\u", "/home/u"),
            ("/home/u", "/home/u"),
        ] {
            spec.folder = folder.into();
            assert_eq!(cli_folder(&spec), seen);
        }
    }

    #[test]
    fn the_settings_name_the_held_servers_and_stop_the_hooks() {
        let v: Value = serde_json::from_str(&launch_settings(&["a \"b\"".into()])).unwrap();
        assert_eq!(
            v,
            json!({ "disabledMcpjsonServers": ["a \"b\""], "disableAllHooks": true })
        );
    }
}
