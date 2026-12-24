//! "A project or account registry was written." A leaf: the writers name no listener, and the
//! crate root wires one (`cohorte` regroups its streams on it).

use std::sync::OnceLock;

type Hook = Box<dyn Fn() + Send + Sync>;

static HOOK: OnceLock<Hook> = OnceLock::new();

/// Called once, from the crate root's `.setup()`. The hook must not block: writers call it while
/// holding their registry lock.
pub fn register(hook: impl Fn() + Send + Sync + 'static) {
    let _ = HOOK.set(Box::new(hook));
}

pub(crate) fn changed() {
    if let Some(hook) = HOOK.get() {
        hook();
    }
}
