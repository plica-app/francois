//! `<app config dir>/mcp/sign-ins.json` (FR-15): which servers were seen signed in to. The CLI says
//! neither that a connected server uses a sign-in nor that a missing one expired.
//!
//! No token and no address. A missing or broken file only costs the words "signed in" and "expired".

use crate::session::path_eq;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Entry {
    account_id: String,
    server_id: String,
    /// The main repository root; null for a server that is not tied to a project.
    root: Option<String>,
    at: u64,
}

#[derive(Serialize, Deserialize)]
struct Document {
    version: u32,
    entries: Vec<Entry>,
}

pub struct SignInRecord {
    path: Option<PathBuf>,
    entries: Mutex<Vec<Entry>>,
}

fn same_root(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => path_eq(a, b),
        _ => false,
    }
}

impl SignInRecord {
    /// `None`: kept in memory only (no config dir).
    pub fn load(path: Option<PathBuf>) -> Self {
        let entries = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<Document>(&bytes).ok())
            .filter(|doc| doc.version == 1)
            .map(|doc| doc.entries)
            .unwrap_or_default();
        SignInRecord {
            path,
            entries: Mutex::new(entries),
        }
    }

    pub fn has(&self, account_id: &str, server_id: &str, root: Option<&str>) -> bool {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|e| {
                e.account_id == account_id
                    && e.server_id == server_id
                    && same_root(e.root.as_deref(), root)
            })
    }

    /// The server went from `needsSignIn` to `connected`.
    pub fn add(&self, account_id: &str, server_id: &str, root: Option<&str>) {
        if self.has(account_id, server_id, root) {
            return;
        }
        self.change(|entries| {
            entries.push(Entry {
                account_id: account_id.into(),
                server_id: server_id.into(),
                root: root.map(str::to_string),
                at: crate::ids::now_ms(),
            })
        });
    }

    /// After a sign-out or a removal.
    pub fn remove(&self, account_id: &str, server_id: &str, root: Option<&str>) {
        self.change(|entries| {
            entries.retain(|e| {
                e.account_id != account_id
                    || e.server_id != server_id
                    || !same_root(e.root.as_deref(), root)
            })
        });
    }

    pub fn remove_account(&self, account_id: &str) {
        self.change(|entries| entries.retain(|e| e.account_id != account_id));
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<Entry>)) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let before = entries.clone();
        edit(&mut entries);
        let (Some(path), true) = (&self.path, *entries != before) else {
            return;
        };
        let doc = Document {
            version: 1,
            entries: entries.clone(),
        };
        let written = serde_json::to_vec_pretty(&doc)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                crate::fs_util::write_atomic(path, &bytes)
            });
        if let Err(e) = written {
            eprintln!("mcp: could not write the sign-in record: {}", e.kind());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::TempDir;

    #[test]
    fn a_sign_in_is_kept_per_account_server_and_root() {
        let dir = TempDir::new("record");
        let path = dir.path().join("mcp").join("sign-ins.json");
        let record = SignInRecord::load(Some(path.clone()));
        record.add("a1", "linear", None);
        record.add("a1", "linear", None);
        record.add("a1", "acme", Some("/repo"));
        record.add("a2", "linear", None);

        let record = SignInRecord::load(Some(path.clone()));
        assert!(record.has("a1", "linear", None));
        assert!(!record.has("a1", "linear", Some("/repo")));
        assert!(record.has("a1", "acme", Some("/repo/")));
        assert!(!record.has("a1", "acme", Some("/other")));

        record.remove("a1", "linear", None);
        record.remove_account("a2");
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(doc["version"], 1);
        let entries = doc["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        let mut keys: Vec<_> = entries[0].as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["accountId", "at", "root", "serverId"]);
    }

    #[test]
    fn a_missing_or_broken_file_is_an_empty_record() {
        let dir = TempDir::new("record");
        let path = dir.path().join("sign-ins.json");
        assert!(!SignInRecord::load(Some(path.clone())).has("a", "s", None));
        std::fs::write(&path, "{ nope").unwrap();
        let record = SignInRecord::load(Some(path));
        record.add("a", "s", None);
        assert!(record.has("a", "s", None));
    }
}
