//! FR-1 (who uses Cohorte), FR-2 (which folder) and the grouping of FR-3.

use super::{GroupKey, Member};
use crate::project::{cohorte_dir_refusal, CohorteDirPlaces};
use std::collections::BTreeMap;
use std::path::Path;

/// A registered project, as this domain needs it.
pub(super) struct ProjectInput {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) root: String,
    pub(super) cohorte_dir: Option<String>,
    pub(super) account_id: Option<String>,
}

/// What an account id stands for when picking a folder.
pub(super) enum AccountFolder {
    /// The built-in account: no `CLAUDE_CONFIG_DIR`.
    BuiltIn,
    Claude(String),
    /// Not a Claude account, or unknown: fall through.
    Other,
}

/// FR-1: existence only — Francois opens neither file.
pub(super) fn uses_cohorte(root: &str) -> bool {
    let root = Path::new(root);
    root.join("PIPELINE.md").is_file() && root.join(".claude").join("pipeline.json").is_file()
}

/// FR-2: `None` = the built-in account's folder.
pub(super) fn config_folder(
    cohorte_dir: Option<&str>,
    project_account: Option<&str>,
    app_default: &str,
    account: &dyn Fn(&str) -> AccountFolder,
) -> Option<String> {
    if let Some(dir) = cohorte_dir {
        return Some(dir.to_string());
    }
    for id in project_account.into_iter().chain([app_default]) {
        match account(id) {
            AccountFolder::BuiltIn => return None,
            AccountFolder::Claude(dir) => return Some(dir),
            AccountFolder::Other => {}
        }
    }
    None
}

/// FR-3: sets aside the Cohorte projects whose own `cohorteDir` cannot be right, by their id.
/// What is left is what [`plan`] groups.
pub(super) fn separate(
    projects: Vec<ProjectInput>,
    home: Option<&Path>,
    account_folders: &[String],
) -> (Vec<ProjectInput>, Vec<String>) {
    let roots: Vec<(String, String)> = projects
        .iter()
        .map(|p| (p.id.clone(), p.root.clone()))
        .collect();
    let (mut kept, mut misplaced) = (Vec::new(), Vec::new());
    for project in projects {
        let wrong = project
            .cohorte_dir
            .as_deref()
            .filter(|_| uses_cohorte(&project.root))
            .is_some_and(|dir| {
                let other_roots: Vec<String> = roots
                    .iter()
                    .filter(|(id, _)| *id != project.id)
                    .map(|(_, root)| root.clone())
                    .collect();
                let places = CohorteDirPlaces {
                    own_root: &project.root,
                    other_roots: &other_roots,
                    home,
                    account_folders,
                };
                cohorte_dir_refusal(dir, &places).is_some()
            });
        if wrong {
            misplaced.push(project.id);
        } else {
            kept.push(project);
        }
    }
    (kept, misplaced)
}

/// The groups to run: one per (folder, WSL distro), with the Cohorte projects in each.
pub(super) fn plan(
    projects: &[ProjectInput],
    app_default: &str,
    account: &dyn Fn(&str) -> AccountFolder,
) -> BTreeMap<GroupKey, Vec<Member>> {
    let mut groups: BTreeMap<GroupKey, Vec<Member>> = BTreeMap::new();
    for project in projects.iter().filter(|p| uses_cohorte(&p.root)) {
        let key = GroupKey {
            folder: config_folder(
                project.cohorte_dir.as_deref(),
                project.account_id.as_deref(),
                app_default,
                account,
            ),
            distro: crate::wsl::wsl_unc_to_linux(&project.root).map(|(distro, _)| distro),
        };
        groups
            .entry(key)
            .or_default()
            .push(Member::new(&project.id, &project.name, &project.root));
    }
    // Registry order follows `lastUsedAt`: not a membership change.
    for members in groups.values_mut() {
        members.sort_by(|a, b| a.project_id.cmp(&b.project_id));
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::super::testutil::TempDir;
    use super::*;

    fn accounts(id: &str) -> AccountFolder {
        match id {
            "default" => AccountFolder::BuiltIn,
            "work" => AccountFolder::Claude("/cfg/work".into()),
            "perso" => AccountFolder::Claude("/cfg/perso".into()),
            _ => AccountFolder::Other,
        }
    }

    fn cohorte_root(dir: &TempDir, name: &str) -> String {
        dir.write(&format!("{name}/PIPELINE.md"), "");
        dir.write(&format!("{name}/.claude/pipeline.json"), "{}");
        dir.path(name)
    }

    fn input(id: &str, root: &str, dir: Option<&str>, account: Option<&str>) -> ProjectInput {
        ProjectInput {
            id: id.into(),
            name: id.into(),
            root: root.into(),
            cohorte_dir: dir.map(String::from),
            account_id: account.map(String::from),
        }
    }

    #[test]
    fn a_project_uses_cohorte_only_with_both_files() {
        let dir = TempDir::new("uses");
        assert!(uses_cohorte(&cohorte_root(&dir, "yes")));
        dir.write("half/PIPELINE.md", "");
        assert!(!uses_cohorte(&dir.path("half")));
        dir.write("other/.claude/pipeline.json", "{}");
        assert!(!uses_cohorte(&dir.path("other")));
    }

    #[test]
    fn the_override_wins_then_the_project_account_then_the_app_default() {
        let pick = |dir, account, app| config_folder(dir, account, app, &accounts);
        assert_eq!(pick(Some("/o"), Some("work"), "perso"), Some("/o".into()));
        assert_eq!(pick(None, Some("work"), "perso"), Some("/cfg/work".into()));
        assert_eq!(pick(None, None, "perso"), Some("/cfg/perso".into()));
        // The built-in account is a choice, not a gap to fall through.
        assert_eq!(pick(None, Some("default"), "perso"), None);
        // A non-Claude account falls back to the app's default, then the built-in.
        assert_eq!(
            pick(None, Some("codex"), "perso"),
            Some("/cfg/perso".into())
        );
        assert_eq!(pick(None, Some("codex"), "grok"), None);
    }

    #[test]
    fn projects_sharing_a_folder_share_a_group_and_others_are_left_out() {
        let dir = TempDir::new("plan");
        let (a, b, c) = (
            cohorte_root(&dir, "a"),
            cohorte_root(&dir, "b"),
            cohorte_root(&dir, "c"),
        );
        dir.write("plain/README.md", "");
        let groups = plan(
            &[
                input("a", &a, None, Some("work")),
                input("b", &b, None, Some("work")),
                input("c", &c, Some("/override"), Some("work")),
                input("plain", &dir.path("plain"), None, None),
            ],
            "default",
            &accounts,
        );
        let ids: Vec<(Option<&str>, Vec<&str>)> = groups
            .iter()
            .map(|(k, m)| {
                (
                    k.folder.as_deref(),
                    m.iter().map(|m| m.project_id.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            ids,
            vec![
                (Some("/cfg/work"), vec!["a", "b"]),
                (Some("/override"), vec!["c"]),
            ]
        );
        assert!(groups.keys().all(|k| k.distro.is_none()));
    }

    #[cfg(windows)]
    #[test]
    fn a_wsl_root_is_its_own_group_matched_by_its_linux_path() {
        // uses_cohorte cannot be satisfied for a UNC root in a test: the member is checked alone.
        let member = Member::new("w", "w", "\\\\wsl.localhost\\Ubuntu\\home\\u\\api");
        assert_eq!(member.root, Member::new("w", "w", "/home/u/api").root);
    }
}
