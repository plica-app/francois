//! The local settings of remote-origin sessions: `<app data>/remote-origin.json`.
//!
//! Local by construction: no IPC command or pipe verb writes this file; the person edits it on
//! the machine (MI-8 may add a settings screen). A missing, unreadable or malformed file reads as
//! the defaults, which are the restrictive ones — fail closed. The one write Francois makes is a
//! lockout (PLIC-31, [`turn_missions_off_in`]): `missions` back to `false`, as the person would.

use serde::Deserialize;
use std::path::Path;

pub(crate) const FILE_NAME: &str = "remote-origin.json";

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct RemoteOriginSettings {
    /// Take mission offers from Hameau (`mission.offer`, PLIC-28). Default `false`: missions are
    /// off until the person turns them on, on this machine (spec: "missions off by default,
    /// turned on in its own settings only").
    pub missions: bool,
    /// Include the ticket's comments in the brief. Default `false` (ticket PLIC-29: « commentaires
    /// exclus par défaut pour l'origine distante »).
    pub include_jira_comments: bool,
    /// Run the mapping's start transition when the session starts. Default `false` (invariant
    /// 14: no Jira write at start unless a local setting explicitly allows it).
    pub jira_start_write: bool,
    /// Lower the cards-per-hour cap (`mission::desk::Limits`); a higher value is ignored.
    pub cards_per_hour: Option<u32>,
    /// Lower the refusals-in-a-row before lockout; a higher value is ignored.
    pub refusals_before_lockout: Option<u32>,
}

/// A lockout (PLIC-31 M2): `missions: false` in `dir`'s file, every other key kept. `false` when
/// the file cannot be read as an object or written — the desk then holds the lockout in memory.
pub(crate) fn turn_missions_off_in(dir: &Path) -> bool {
    let path = dir.join(FILE_NAME);
    let mut doc = match std::fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => return false,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(_) => return false,
    };
    doc.insert("missions".into(), serde_json::Value::Bool(false));
    let Ok(bytes) = serde_json::to_vec_pretty(&serde_json::Value::Object(doc)) else {
        return false;
    };
    crate::fs_util::write_atomic(&path, &bytes).is_ok()
}

/// [`turn_missions_off_in`] in the app's data folder.
pub(crate) fn turn_missions_off(app: &tauri::AppHandle) -> bool {
    use tauri::Manager;
    app.path()
        .app_data_dir()
        .map(|d| turn_missions_off_in(&d))
        .unwrap_or(false)
}

/// The settings in `dir`, the defaults when the file is absent or not valid JSON.
pub(crate) fn load_from(dir: &Path) -> RemoteOriginSettings {
    std::fs::read_to_string(dir.join(FILE_NAME))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub(crate) fn load(app: &tauri::AppHandle) -> RemoteOriginSettings {
    use tauri::Manager;
    app.path()
        .app_data_dir()
        .map(|d| load_from(&d))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("fr-remote-settings-{}", crate::session::uuid()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn absent_means_comments_out_and_no_jira_write() {
        let d = dir();
        assert_eq!(load_from(&d), RemoteOriginSettings::default());
        assert!(!load_from(&d).include_jira_comments);
        assert!(!load_from(&d).jira_start_write);
        assert!(!load_from(&d).missions);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_lockout_turns_missions_off_and_keeps_the_rest() {
        let d = dir();
        std::fs::write(
            d.join(FILE_NAME),
            r#"{"missions":true,"includeJiraComments":true,"cardsPerHour":2}"#,
        )
        .unwrap();
        assert!(load_from(&d).missions);
        assert!(turn_missions_off_in(&d));
        let s = load_from(&d);
        assert!(!s.missions);
        assert!(s.include_jira_comments);
        assert_eq!(s.cards_per_hour, Some(2));
        // A file that is not an object is not overwritten: the desk holds the lockout instead.
        std::fs::write(d.join(FILE_NAME), "[1]").unwrap();
        assert!(!turn_missions_off_in(&d));
        assert_eq!(std::fs::read_to_string(d.join(FILE_NAME)).unwrap(), "[1]");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn malformed_fails_closed() {
        let d = dir();
        std::fs::write(d.join(FILE_NAME), "{ not json").unwrap();
        assert_eq!(load_from(&d), RemoteOriginSettings::default());
        std::fs::write(d.join(FILE_NAME), r#"{"includeJiraComments":"yes"}"#).unwrap();
        assert_eq!(load_from(&d), RemoteOriginSettings::default());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_local_opt_in_is_read() {
        let d = dir();
        std::fs::write(
            d.join(FILE_NAME),
            r#"{"includeJiraComments":true,"jiraStartWrite":true,"other":1}"#,
        )
        .unwrap();
        let s = load_from(&d);
        assert!(s.include_jira_comments && s.jira_start_write);
        assert!(!s.missions, "missions stay off unless named");
        std::fs::write(d.join(FILE_NAME), r#"{"missions":true}"#).unwrap();
        assert!(load_from(&d).missions);
        let _ = std::fs::remove_dir_all(d);
    }
}
