//! PLIC-31 (MI-11 N2): the desk's counters survive a restart — the cards of the last hour
//! ([`super::desk::Limits::cards_per_hour`]), the person's refusals in a row, and a lockout that
//! could not be written to the settings. Without this, quitting and reopening Francois reset
//! the hourly cap and the refusal count.
//!
//! One JSON file beside `remote-origin.json`: `<app data>/mission-desk.json`. Absent → nothing
//! counted yet. Present but unreadable (not JSON, a wrong shape, an I/O error) → `Err`: the desk
//! treats it as a lockout (fail closed); the person turns missions back on.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub(crate) const FILE_NAME: &str = "mission-desk.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Counters {
    /// When each card of the last hour arrived (epoch ms).
    pub card_times: Vec<u64>,
    /// The person's refusals since the last started session.
    pub refusals_in_row: u32,
    /// A lockout the settings file did not take.
    pub locked: bool,
}

/// The counters saved in `dir`.
pub(crate) fn load_from(dir: &Path) -> Result<Counters, ()> {
    match std::fs::read(dir.join(FILE_NAME)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Counters::default()),
        Err(_) => Err(()),
    }
}

/// Save `c` in `dir`, atomically. `false` when it could not be written.
pub(crate) fn save_in(dir: &Path, c: &Counters) -> bool {
    let Ok(bytes) = serde_json::to_vec_pretty(c) else {
        return false;
    };
    std::fs::create_dir_all(dir).is_ok()
        && crate::fs_util::write_atomic(&dir.join(FILE_NAME), &bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("fr-mission-counters-{}", crate::session::uuid()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn absent_is_nothing_counted_and_a_save_reads_back() {
        let d = dir();
        assert_eq!(load_from(&d), Ok(Counters::default()));
        let c = Counters {
            card_times: vec![1, 2],
            refusals_in_row: 2,
            locked: true,
        };
        assert!(save_in(&d, &c));
        assert_eq!(load_from(&d), Ok(c));
    }

    #[test]
    fn an_unreadable_file_is_an_error_never_a_reset() {
        let d = dir();
        for bad in [
            "",
            "not json",
            "[]",
            r#"{"cardTimes":"x"}"#,
            r#"{"extra":1}"#,
        ] {
            std::fs::write(d.join(FILE_NAME), bad).unwrap();
            assert_eq!(load_from(&d), Err(()), "{bad:?}");
        }
    }
}
