//! When each project's last successful sync ended (`cohorte-syncs.json`, spec §4). A file that is
//! missing, unreadable or of another version is no sync known, never an error.

use super::GroupKey;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Entry {
    at: u64,
    /// With `distro`: the group it ran for. Those of another hold other tickets.
    folder: Option<String>,
    distro: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    syncs: BTreeMap<String, Entry>,
}

#[derive(Default)]
pub(super) struct Synced {
    /// `None`: nothing is kept past this run.
    path: Option<PathBuf>,
    syncs: BTreeMap<String, Entry>,
}

impl Synced {
    pub(super) fn load(path: Option<PathBuf>) -> Synced {
        let syncs = path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
            .filter(|saved| saved.version == VERSION)
            .map(|saved| saved.syncs)
            .unwrap_or_default();
        Synced { path, syncs }
    }

    pub(super) fn at(&self, project_id: &str, key: &GroupKey) -> Option<u64> {
        self.syncs
            .get(project_id)
            .filter(|e| e.folder == key.folder && e.distro == key.distro)
            .map(|e| e.at)
    }

    pub(super) fn record(&mut self, project_id: &str, key: &GroupKey, at: u64) {
        let entry = Entry {
            at,
            folder: key.folder.clone(),
            distro: key.distro.clone(),
        };
        self.syncs.insert(project_id.into(), entry);
        self.save();
    }

    /// Drops the projects that are no longer registered.
    pub(super) fn retain(&mut self, registered: &BTreeSet<String>) {
        let before = self.syncs.len();
        self.syncs.retain(|id, _| registered.contains(id));
        if self.syncs.len() != before {
            self.save();
        }
    }

    /// A write that fails leaves the time in memory.
    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let saved = Saved {
            version: VERSION,
            syncs: self.syncs.clone(),
        };
        let Ok(bytes) = serde_json::to_vec(&saved) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::fs_util::write_atomic(path, &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::TempDir;
    use super::*;

    fn key(folder: Option<&str>, distro: Option<&str>) -> GroupKey {
        GroupKey::new(folder, distro)
    }

    #[test]
    fn a_time_is_read_back_only_for_its_folder_and_distro() {
        let dir = TempDir::new("synced");
        let path = PathBuf::from(dir.path("data/cohorte-syncs.json"));
        Synced::load(Some(path.clone())).record("a", &key(None, None), 5);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            serde_json::json!({
                "version": 1,
                "syncs": {"a": {"at": 5, "folder": null, "distro": null}}
            })
        );
        let synced = Synced::load(Some(path));
        assert_eq!(synced.at("a", &key(None, None)), Some(5));
        assert_eq!(synced.at("a", &key(Some("/cfg"), None)), None);
        assert_eq!(synced.at("a", &key(None, Some("Ubuntu"))), None);
        assert_eq!(synced.at("b", &key(None, None)), None);
    }

    #[test]
    fn an_unreadable_or_other_version_file_knows_nothing() {
        let dir = TempDir::new("synced-bad");
        for text in [
            "not json",
            r#"{"version":2,"syncs":{"a":{"at":5,"folder":null,"distro":null}}}"#,
        ] {
            dir.write("s.json", text);
            let synced = Synced::load(Some(dir.path("s.json").into()));
            assert_eq!(synced.at("a", &key(None, None)), None, "{text}");
        }
        let missing = Synced::load(Some(dir.path("none.json").into()));
        assert_eq!(missing.at("a", &key(None, None)), None);
    }

    #[test]
    fn a_write_that_fails_keeps_the_time_and_the_sweep_drops_the_unregistered() {
        let dir = TempDir::new("synced-fail");
        dir.write("file", "");
        // A file where a folder is needed.
        let mut synced = Synced::load(Some(dir.path("file/s.json").into()));
        synced.record("a", &key(None, None), 1);
        synced.record("b", &key(None, None), 2);
        synced.retain(&BTreeSet::from(["b".to_string()]));
        assert_eq!(synced.at("a", &key(None, None)), None);
        assert_eq!(synced.at("b", &key(None, None)), Some(2));
    }
}
