//! The local settings of remote-origin sessions: `<app data>/remote-origin.json`.
//!
//! Local by construction: no IPC command or pipe verb writes this file; the person edits it on
//! the machine (MI-8 may add a settings screen). A missing, unreadable or malformed file reads as
//! the defaults, which are the restrictive ones — fail closed.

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
