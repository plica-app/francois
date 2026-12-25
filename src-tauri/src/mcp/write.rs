//! Atomic edits of `.claude.json` and `.mcp.json` that keep every unknown key (FR-45).
//!
//! One lock per file among Francois' own writers. The file is read right before it is written, and
//! one that does not parse, or whose shape is not the expected one, is never written.

use super::commands::{not_written, unreadable};
use super::context::ContextSpec;
use super::files::{self, Entry};
use super::{McpErrorDetail, McpScope};
use crate::ipc::AppError;
use crate::permissions::write_json_atomic;
use crate::session::path_eq;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};

static BUSY: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
static FREED: Condvar = Condvar::new();

/// Where the entries of a scope are.
pub struct Place {
    pub file: PathBuf,
    pub scope: McpScope,
    /// The key under `projects`, for the local scope.
    project: Option<String>,
}

impl Place {
    /// For a new entry.
    pub fn new(spec: &ContextSpec, scope: McpScope) -> Result<Self, AppError> {
        let file = match scope {
            McpScope::Project => spec
                .host_folder
                .as_ref()
                .map(|host| Path::new(host).join(".mcp.json")),
            McpScope::Local | McpScope::User => files::claude_json(spec),
        };
        Ok(Place {
            file: file.ok_or_else(|| McpErrorDetail::NotAllowed.into_error())?,
            scope,
            project: (scope == McpScope::Local).then(|| files::main_root(spec)),
        })
    }

    /// Where an entry was read: a `.mcp.json` may be a parent folder's.
    pub fn of(spec: &ContextSpec, entry: &Entry) -> Self {
        Place {
            file: entry.file.clone(),
            scope: entry.scope,
            project: (entry.scope == McpScope::Local).then(|| files::main_root(spec)),
        }
    }

    /// Where `claude mcp` finds the entry: a `.mcp.json` is looked up in the folder it runs in.
    pub fn folder_spec(&self, spec: &ContextSpec) -> ContextSpec {
        let mut spec = spec.clone();
        let host = spec.host_folder.as_deref().map(Path::new);
        if let (McpScope::Project, Some(dir)) = (self.scope, self.file.parent()) {
            if host != Some(dir) {
                spec.folder = dir.to_string_lossy().into_owned();
                spec.host_folder = Some(spec.folder.clone());
            }
        }
        spec
    }

    /// Waits for whoever else is writing this file.
    pub fn lock(&self) -> Locked<'_> {
        Locked {
            place: self,
            _file: lock_file(&self.file),
        }
    }
}

pub struct FileLock(PathBuf);

pub fn lock_file(path: &Path) -> FileLock {
    let mut busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
    while !busy
        .get_or_insert_with(HashSet::new)
        .insert(path.to_path_buf())
    {
        busy = FREED.wait(busy).unwrap_or_else(PoisonError::into_inner);
    }
    FileLock(path.to_path_buf())
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let mut busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(busy) = busy.as_mut() {
            busy.remove(&self.0);
        }
        FREED.notify_all();
    }
}

/// Missing or blank reads as `{}`.
pub fn read(path: &Path) -> Result<Value, AppError> {
    files::read_object(path)
        .map(|doc| doc.unwrap_or_else(|| json!({})))
        .map_err(|()| unreadable(path))
}

/// The keys Claude Code would call the same project. The exact one first: on Windows two may differ
/// by their case only.
pub fn project_key(projects: &Map<String, Value>, key: &str) -> Option<String> {
    if projects.contains_key(key) {
        return Some(key.to_string());
    }
    projects.keys().find(|k| path_eq(k, key)).cloned()
}

pub struct Locked<'a> {
    pub place: &'a Place,
    _file: FileLock,
}

impl Locked<'_> {
    /// `edit` sees the scope's servers as they are now. Written only if it succeeds and changed one.
    pub fn servers<T>(
        &self,
        edit: impl FnOnce(&mut Map<String, Value>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let file = &self.place.file;
        let mut doc = read(file)?;
        let node = match &self.place.project {
            None => &mut doc,
            Some(key) => {
                let root = doc.as_object_mut().ok_or_else(|| unreadable(file))?;
                let projects = root.entry("projects").or_insert_with(|| json!({}));
                let projects = projects.as_object_mut().ok_or_else(|| unreadable(file))?;
                let key = project_key(projects, key).unwrap_or_else(|| key.clone());
                projects.entry(key).or_insert_with(|| json!({}))
            }
        };
        let node = node.as_object_mut().ok_or_else(|| unreadable(file))?;
        let before = match node.get("mcpServers") {
            None => Map::new(),
            Some(servers) => servers
                .as_object()
                .cloned()
                .ok_or_else(|| unreadable(file))?,
        };
        let mut servers = before.clone();
        let out = edit(&mut servers)?;
        if servers != before {
            node.insert("mcpServers".into(), Value::Object(servers));
            write_json_atomic(file, &doc).map_err(|_| not_written(file))?;
        }
        Ok(out)
    }

    pub fn get(&self, name: &str) -> Result<Option<Value>, AppError> {
        self.servers(|servers| Ok(servers.get(name).cloned()))
    }

    /// `None` removes it. The other entries keep their order.
    pub fn set(&self, name: &str, entry: Option<Value>) -> Result<(), AppError> {
        self.servers(|servers| {
            match entry {
                Some(entry) => servers.insert(name.to_string(), entry),
                None => servers.shift_remove(name),
            };
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::World;

    fn place(w: &World, scope: McpScope) -> Place {
        Place::new(&w.spec(), scope).unwrap()
    }

    fn reason(error: AppError) -> Value {
        error.detail.unwrap()["reason"].clone()
    }

    #[test]
    fn each_scope_has_its_own_place_and_the_rest_of_the_file_is_kept() {
        let w = World::new();
        let text = format!(
            r#"{{"zeta":1,"projects":{{"{}":{{"hasTrustDialogAccepted":true,"history":[1]}}}},"alpha":{{"b":2,"a":1}}}}"#,
            w.root_key()
        );
        w.write_text("config/.claude.json", &text);
        w.write_text(
            "repo/.mcp.json",
            "\u{feff}{\"$schema\":\"s\",\"mcpServers\":{\"z\":{\"command\":\"z\",\"x\":1},\"a\":{},\"m\":{}}}",
        );
        for scope in [McpScope::Local, McpScope::User, McpScope::Project] {
            let place = place(&w, scope);
            place
                .lock()
                .set("new", Some(json!({ "url": "u" })))
                .unwrap();
        }
        let doc = w.read("config/.claude.json");
        let keys: Vec<_> = doc.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["zeta", "projects", "alpha", "mcpServers"]);
        assert_eq!(doc["alpha"].to_string(), r#"{"b":2,"a":1}"#);
        assert_eq!(doc["mcpServers"], json!({ "new": { "url": "u" } }));
        assert_eq!(
            doc["projects"][w.root_key()],
            json!({ "hasTrustDialogAccepted": true, "history": [1],
                    "mcpServers": { "new": { "url": "u" } } })
        );

        place(&w, McpScope::Project).lock().set("z", None).unwrap();
        assert_eq!(
            w.read("repo/.mcp.json").to_string(),
            r#"{"$schema":"s","mcpServers":{"a":{},"m":{},"new":{"url":"u"}}}"#
        );
    }

    #[test]
    fn an_unreadable_or_misshapen_file_is_never_written() {
        let w = World::new();
        let node = |v: &str| format!(r#"{{"projects":{{"{}":{v}}}}}"#, w.root_key());
        for (rel, scope, text) in [
            (
                "repo/.mcp.json",
                McpScope::Project,
                "{ // mine\n}".to_string(),
            ),
            ("repo/.mcp.json", McpScope::Project, "[]".into()),
            (
                "repo/.mcp.json",
                McpScope::Project,
                r#"{"mcpServers":[]}"#.into(),
            ),
            ("config/.claude.json", McpScope::User, "{ nope".into()),
            (
                "config/.claude.json",
                McpScope::Local,
                r#"{"projects":[]}"#.into(),
            ),
            ("config/.claude.json", McpScope::Local, node("7")),
            (
                "config/.claude.json",
                McpScope::Local,
                node(r#"{"mcpServers":"x"}"#),
            ),
        ] {
            w.write_text(rel, &text);
            let place = place(&w, scope);
            let error = place.lock().set("new", Some(json!({}))).unwrap_err();
            assert_eq!(reason(error), "unreadableFile", "{text}");
            assert_eq!(std::fs::read_to_string(w.path(rel)).unwrap(), text);
        }
    }

    #[test]
    fn nothing_is_written_when_nothing_changed() {
        let w = World::new();
        // The layout would change if the file were written again.
        let text = "{\"mcpServers\":{\"a\":{\"command\":\"x\"}}}";
        w.write_text("repo/.mcp.json", text);
        let place = place(&w, McpScope::Project);
        place
            .lock()
            .set("a", Some(json!({ "command": "x" })))
            .unwrap();
        place.lock().set("nope", None).unwrap();
        assert_eq!(std::fs::read_to_string(&place.file).unwrap(), text);
        std::fs::remove_file(&place.file).unwrap();
        place.lock().set("nope", None).unwrap();
        assert!(!place.file.exists());
    }

    #[test]
    fn writers_of_one_file_wait_for_each_other() {
        let w = World::new();
        std::thread::scope(|s| {
            for i in 0..8 {
                let w = &w;
                s.spawn(move || {
                    let place = place(w, McpScope::User);
                    place.lock().set(&format!("s{i}"), Some(json!({}))).unwrap();
                });
            }
        });
        let doc = w.read("config/.claude.json");
        assert_eq!(doc["mcpServers"].as_object().unwrap().len(), 8);
    }

    #[cfg(windows)]
    #[test]
    fn a_key_of_another_case_is_the_same_project() {
        let w = World::new();
        let other = w.root_key().to_lowercase();
        assert_ne!(other, w.root_key());
        w.set_claude_json(&json!({ "projects": { other.clone(): { "k": 1 } } }));
        let place = place(&w, McpScope::Local);
        place.lock().set("a", Some(json!({}))).unwrap();
        assert_eq!(
            w.read("config/.claude.json")["projects"],
            json!({ other: { "k": 1, "mcpServers": { "a": {} } } })
        );
    }
}
