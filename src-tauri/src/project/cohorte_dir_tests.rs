use super::*;
use crate::project::testutil::*;
use serde_json::json;
use std::path::PathBuf;
use CohorteDirRefusal as R;

/// A home with a project, another project and the folders of FR-1.
struct World {
    home: PathBuf,
    own: String,
    others: Vec<String>,
    accounts: Vec<String>,
}

impl World {
    fn new(tag: &str) -> World {
        let home = tmp_root(tag);
        let dir = |name: &str| {
            std::fs::create_dir_all(home.join(name)).unwrap();
            normalize_root(&home.join(name).to_string_lossy())
        };
        let file = |name: &str| std::fs::write(home.join(name), "{}").unwrap();
        let own = dir("dev/app");
        let other = dir("dev/other");
        let signed_out = dir("accounts/work");
        dir(".claude");
        dir(".claude-perso");
        dir("dev/app/.claude");
        dir("plain");
        dir("system/.claude");
        file(".claude.json");
        file(".claude-perso/.claude.json");
        // Left by a Cohorte run with a wrong folder.
        file("dev/app/.claude.json");
        file("dev/app/.claude/settings.json");
        file("system/.claude.json");
        file("file");
        World {
            own,
            others: vec![other],
            accounts: vec![signed_out],
            home,
        }
    }

    fn path(&self, name: &str) -> String {
        normalize_root(&self.home.join(name).to_string_lossy())
    }

    fn places(&self) -> CohorteDirPlaces<'_> {
        CohorteDirPlaces {
            own_root: &self.own,
            other_roots: &self.others,
            home: Some(&self.home),
            account_folders: &self.accounts,
        }
    }

    fn refusal(&self, path: &str) -> Option<R> {
        cohorte_dir_refusal(path, &self.places())
    }
}

impl Drop for World {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.home).ok();
    }
}

#[test]
fn each_row_of_what_a_claude_folder_is() {
    let world = World::new("claude-rows");
    for (name, expected) in [
        ("missing", Some(R::Missing)),
        ("file", Some(R::Missing)),
        ("dev/app", Some(R::OwnRoot)),
        ("dev/other", Some(R::NotClaude)),
        ("", Some(R::NotClaude)),
        ("accounts/work", None),
        (".claude", None),
        (".claude-perso", None),
        ("system/.claude", None),
        ("dev/app/.claude", Some(R::NotClaude)),
        ("plain", Some(R::NotClaude)),
    ] {
        assert_eq!(world.refusal(&world.path(name)), expected, "{name:?}");
    }
    assert_eq!(world.refusal("relative"), Some(R::Missing));
    assert_eq!(world.refusal(""), Some(R::Missing));
}

#[cfg(unix)]
#[test]
fn folders_are_compared_with_their_symlinks_resolved() {
    let world = World::new("claude-links");
    std::os::unix::fs::symlink(&world.own, world.home.join("link")).unwrap();
    std::os::unix::fs::symlink(world.path("accounts/work"), world.home.join("acc")).unwrap();
    assert_eq!(world.refusal(&world.path("link")), Some(R::OwnRoot));
    assert_eq!(world.refusal(&world.path("acc")), None);
}

#[test]
fn only_the_home_of_a_distribution_is_a_distribution_home() {
    for home in [
        r"\\wsl.localhost\Ubuntu\root",
        r"\\wsl$\Ubuntu\home\u",
        r"\\wsl.localhost\Ubuntu\home\u\",
    ] {
        assert!(is_distro_home(home), "{home}");
    }
    for other in [
        r"\\wsl.localhost\Ubuntu\home",
        r"\\wsl.localhost\Ubuntu\home\u\.claude",
        "/home/u",
        "/root",
    ] {
        assert!(!is_distro_home(other), "{other}");
    }
}

#[test]
fn the_folder_is_trimmed_expanded_and_refused_with_its_sentence() {
    let world = World::new("claude-sentences");
    let places = world.places();
    assert_eq!(
        validate("  ~/.claude-perso/ ", &places).unwrap(),
        world.path(".claude-perso")
    );
    for (raw, message) in [
        ("~", NOT_CLAUDE_MSG),
        ("~/dev/app", OWN_ROOT_MSG),
        ("~/plain", NOT_CLAUDE_MSG),
        ("~/missing", MISSING_MSG),
        ("~other", MISSING_MSG),
        ("  ", MISSING_MSG),
    ] {
        assert_eq!(
            validate(raw, &places).unwrap_err(),
            AppError::new(ErrorCode::InvalidInput, message),
            "{raw:?}"
        );
    }
}

#[test]
fn omitted_null_and_string_are_three_different_requests() {
    assert_eq!(requested(None).unwrap(), None);
    assert_eq!(requested(Some(&Value::Null)).unwrap(), Some(None));
    assert_eq!(
        requested(Some(&json!(" x "))).unwrap(),
        Some(Some(" x ".into()))
    );
    assert_eq!(
        requested(Some(&json!(3))).unwrap_err().code,
        ErrorCode::InvalidInput
    );
}

fn registry(world: &World, cohorte_dir: Option<&str>) -> ProjectRegistry {
    let state = ProjectRegistry::default();
    let mut own = project_fixture("p1", "a", &world.own, 1);
    own.cohorte_dir = cohorte_dir.map(String::from);
    let other = project_fixture("p2", "b", &world.others[0], 2);
    state.doc.lock().unwrap().projects.extend([own, other]);
    state
}

#[test]
fn a_refused_folder_stops_the_update_before_any_write() {
    let world = World::new("claude-patch");
    let state = registry(&world, None);
    let check = |root: Option<&str>, dir: &str| {
        check_patch(
            &state,
            "p1",
            root,
            Some(Some(dir.into())),
            Some(&world.home),
            &world.accounts,
        )
    };
    assert_eq!(
        check(None, "~/dev/other").unwrap_err().message,
        NOT_CLAUDE_MSG
    );
    assert_eq!(
        check(Some(&world.path("plain")), "~/plain")
            .unwrap_err()
            .message,
        OWN_ROOT_MSG,
        "the root of the same update is the project's own"
    );
    assert_eq!(
        check(None, "~/.claude-perso").unwrap(),
        Some(Some(world.path(".claude-perso")))
    );
}

#[test]
fn clearing_omitting_and_an_unknown_project_are_not_judged() {
    let world = World::new("claude-unjudged");
    let state = registry(&world, Some("/gone"));
    let check = |id: &str, patch: CohorteDirPatch| {
        check_patch(&state, id, None, patch, Some(&world.home), &[]).unwrap()
    };
    assert_eq!(
        check("p1", None),
        None,
        "a rename passes with a wrong folder"
    );
    assert_eq!(check("p1", Some(None)), Some(None));
    assert_eq!(
        check("nope", Some(Some("/x".into()))),
        Some(Some("/x".into()))
    );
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
