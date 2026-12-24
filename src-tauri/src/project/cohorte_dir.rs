//! The optional per-project Cohorte folder (`ProjectMeta.cohorteDir`): how `project_update`
//! reads and validates it, and the registry view the `cohorte` domain groups from.

use super::*;
use crate::ipc::{AppError, ErrorCode};
use serde_json::Value;
use std::path::Path;
use tauri::{AppHandle, Manager};

pub const BAD_COHORTE_DIR_MSG: &str = "the Cohorte folder must be an existing absolute directory";

/// `None` leaves the field, `Some(None)` clears it, `Some(Some(dir))` sets it.
pub(crate) type CohorteDirPatch = Option<Option<String>>;

/// Read off the raw payload: a command argument cannot tell an omitted key from `null`.
pub(crate) fn requested(value: Option<&Value>) -> Result<CohorteDirPatch, AppError> {
    match value {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(raw)) => {
            validate(raw, dirs::home_dir().as_deref()).map(|dir| Some(Some(dir)))
        }
        Some(_) => Err(bad_dir()),
    }
}

fn bad_dir() -> AppError {
    AppError::new(ErrorCode::InvalidInput, BAD_COHORTE_DIR_MSG)
}

/// Trimmed, leading `~/` expanded, absolute and existing.
pub(crate) fn validate(raw: &str, home: Option<&Path>) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let expanded = match (trimmed.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest).to_string_lossy().into_owned(),
        _ => trimmed.to_string(),
    };
    validate_root(&expanded).map_err(|_| bad_dir())
}

/// A registered project, as far as picking its Cohorte folder goes.
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub root: String,
    pub cohorte_dir: Option<String>,
    pub account_id: Option<String>,
}

pub fn folder_rows(app: &AppHandle) -> Vec<FolderRow> {
    let Some(state) = app.try_state::<ProjectRegistry>() else {
        return Vec::new();
    };
    let doc = state
        .doc
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    doc.projects
        .iter()
        .map(|p| FolderRow {
            id: p.id.clone(),
            name: p.name.clone(),
            root: p.root.clone(),
            cohorte_dir: p.cohorte_dir.clone(),
            account_id: p.defaults.account_id.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::testutil::*;
    use serde_json::json;

    #[test]
    fn omitted_null_and_string_are_three_different_requests() {
        assert_eq!(requested(None).unwrap(), None);
        assert_eq!(requested(Some(&Value::Null)).unwrap(), Some(None));
        let dir = tmp_root("cohorte-dir-requested");
        let raw = dir.to_string_lossy().into_owned();
        assert_eq!(
            requested(Some(&json!(raw))).unwrap(),
            Some(Some(normalize_root(&raw)))
        );
        assert_eq!(
            requested(Some(&json!(3))).unwrap_err().code,
            ErrorCode::InvalidInput
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_folder_is_trimmed_expanded_and_must_be_an_existing_directory() {
        let home = tmp_root("cohorte-dir-home");
        std::fs::create_dir_all(home.join("cfg")).unwrap();
        std::fs::write(home.join("file"), "x").unwrap();
        let expected = normalize_root(&home.join("cfg").to_string_lossy());
        assert_eq!(validate("  ~/cfg/ ", Some(&home)).unwrap(), expected);
        assert_eq!(validate(&expected, None).unwrap(), expected);
        for bad in ["", "  ", "cfg", "~/missing", "~/file"] {
            assert_eq!(
                validate(bad, Some(&home)).unwrap_err(),
                AppError::new(ErrorCode::InvalidInput, BAD_COHORTE_DIR_MSG),
                "{bad:?}"
            );
        }
        std::fs::remove_dir_all(home).ok();
    }

    #[test]
    fn the_folder_persists_and_is_omitted_when_unset() {
        let dir = tmp_root("cohorte-dir-persist");
        let path = dir.join("projects.json");
        let mut project = project_fixture("p1", "a", &dir.to_string_lossy(), 1);
        assert!(serde_json::to_value(meta_of(&project))
            .unwrap()
            .get("cohorteDir")
            .is_none());
        project.cohorte_dir = Some("/cfg".into());
        assert_eq!(
            serde_json::to_value(meta_of(&project)).unwrap()["cohorteDir"],
            "/cfg"
        );
        save_to(&path, std::slice::from_ref(&project), &[]).unwrap();
        assert_eq!(load_from(&path), vec![project]);
        std::fs::remove_dir_all(dir).ok();
    }
}
