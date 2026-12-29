//! Catches a click that crashes a step, which would otherwise make its batch
//! repeat forever.

use std::{
    cell::Cell,
    panic::{self, AssertUnwindSafe},
    sync::Once,
};

thread_local! {
    static CATCHING: Cell<bool> = const { Cell::new(false) };
}

/// Runs `step`. `None` if it panicked.
///
/// The panic is logged without its message, which may quote the visitor's
/// browser or address.
pub fn catch<T>(step: impl FnOnce() -> T) -> Option<T> {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let usual = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if CATCHING.get() {
                let location = info.location().map(ToString::to_string).unwrap_or_default();
                tracing::error!(location, "A click crashed a step");
            } else {
                usual(info);
            }
        }));
    });
    let before = CATCHING.replace(true);
    let result = panic::catch_unwind(AssertUnwindSafe(step));
    CATCHING.set(before);
    result.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_caught_each_time() {
        for _ in 0..3 {
            assert_eq!(catch(|| 1), Some(1));
            assert_eq!(catch(|| -> u8 { panic!("a click") }), None);
            assert!(!CATCHING.get());
        }
    }
}
