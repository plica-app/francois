//! Loading a restored session's transcript into its in-memory buffer, after the window paints
//! (core-architecture-fixes FR-9).
//!
//! Two callers, one rule. The background thread walks every session; a view that opens a session
//! before the thread reaches it loads that one on demand (FRAN-177), so the session on screen is
//! always first in line and never reads an empty page. Whichever lands first wins, the other is a
//! no-op.

use super::persistence::read_transcript;
use super::*;
use tauri::{AppHandle, Manager};

/// Load `id`'s transcript if it is still pending. `read` runs with NO lock held — it is a file
/// read — and only when there is something to load. True when this call did the loading.
pub(crate) fn hydrate(engine: &Engine, id: &str, read: impl FnOnce() -> Vec<BufBlock>) -> bool {
    if engine.with_session(id, |s| s.transcript_pending) != Some(true) {
        return false;
    }
    let restored = read();
    engine
        .with_session_mut(id, |s| install(s, restored))
        .unwrap_or(false)
}

/// Put the restored blocks BEFORE whatever a turn has added since boot. A block found on both sides
/// is kept as the live one: the file may hold it too, if it settled before the read. A session
/// cleared meanwhile is no longer pending, so its old transcript cannot come back.
fn install(s: &mut Session, mut restored: Vec<BufBlock>) -> bool {
    if !s.transcript_pending {
        return false;
    }
    s.transcript_pending = false;
    let live = std::mem::take(&mut s.block_buffer);
    restored.retain(|b| !live.iter().any(|l| l.block_id == b.block_id));
    restored.extend(live);
    s.block_buffer = restored;
    s.trim_block_buffer();
    true
}

/// core-architecture-fixes FR-9: hydrate every session on a background thread, one at a time,
/// emitting `session.meta` as each buffer lands. `Engine.sessions` is taken PER SESSION — never held
/// across the loop — so a live session is never blocked waiting on this thread.
pub fn spawn_transcript_hydration(app: AppHandle) {
    std::thread::spawn(move || {
        let engine = app.state::<Engine>();
        let ids: Vec<String> = engine.sessions_guard().keys().cloned().collect();
        for id in ids {
            if !hydrate(&engine, &id, || read_transcript(&app, &id)) {
                continue;
            }
            if let Some(meta) = engine.with_session(&id, |s| s.meta(&app)) {
                emit(&app, SessionEvent::Meta { meta });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::testutil::*;

    fn blocks(ids: &[&str]) -> Vec<BufBlock> {
        ids.iter()
            .map(|id| BufBlock {
                streaming: false,
                ..BufBlock::new(id, BlockKind::User)
            })
            .collect()
    }

    fn pending_engine() -> Engine {
        let mut s = test_session();
        s.transcript_pending = true;
        test_engine_with(s)
    }

    fn held(engine: &Engine) -> Vec<String> {
        engine
            .with_session("s1", |s| {
                s.block_buffer.iter().map(|b| b.block_id.clone()).collect()
            })
            .unwrap()
    }

    #[test]
    fn a_session_restored_at_boot_starts_pending() {
        let engine = Engine::default();
        let record = serde_json::json!({ "id": "s1", "name": "a", "cwd": "/tmp" });
        let none = std::collections::HashSet::new();
        persistence::load_session_records(&engine, vec![record], &none, &none);
        assert_eq!(
            engine.with_session("s1", |s| s.transcript_pending),
            Some(true)
        );
    }

    #[test]
    fn a_pending_session_is_loaded_once() {
        let engine = pending_engine();
        assert!(hydrate(&engine, "s1", || blocks(&["a", "b"])));
        assert_eq!(held(&engine), ["a", "b"]);
        assert!(!hydrate(&engine, "s1", || panic!("read again")));
    }

    #[test]
    fn the_file_is_read_with_the_sessions_lock_free() {
        let engine = pending_engine();
        hydrate(&engine, "s1", || {
            assert!(engine.sessions.try_lock().is_ok());
            blocks(&["a"])
        });
    }

    #[test]
    fn a_turn_started_before_the_load_keeps_its_blocks_after_the_history() {
        let engine = pending_engine();
        engine.with_session_mut("s1", |s| {
            s.status = "running".into();
            s.block_buffer = blocks(&["b", "c"]);
        });
        // "b" settled before the read, so the file holds it too.
        assert!(hydrate(&engine, "s1", || blocks(&["a", "b"])));
        assert_eq!(held(&engine), ["a", "b", "c"]);
    }

    #[test]
    fn a_session_cleared_during_the_read_stays_empty() {
        let engine = pending_engine();
        let landed = hydrate(&engine, "s1", || {
            let mut map = engine.sessions.lock().unwrap();
            crate::session::commands::apply_clear(&mut map, "s1");
            blocks(&["a"])
        });
        assert!(!landed);
        assert!(held(&engine).is_empty());
    }

    #[test]
    fn a_long_transcript_is_trimmed_and_says_so() {
        let engine = pending_engine();
        let ids: Vec<String> = (0..TRANSCRIPT_BUFFER_CAP + 5)
            .map(|i| format!("b{i}"))
            .collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        hydrate(&engine, "s1", || blocks(&ids));
        assert_eq!(held(&engine).len(), TRANSCRIPT_BUFFER_CAP);
        assert_eq!(
            engine.with_session("s1", |s| s.transcript_truncated),
            Some(true)
        );
    }

    #[test]
    fn an_unknown_session_is_not_read() {
        assert!(!hydrate(&pending_engine(), "nope", || panic!("read")));
    }
}
