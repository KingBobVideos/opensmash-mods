//! Detailed tracing is compiled out of the performance build, including its
//! argument evaluation. Startup/version/signature failures use the boot sink.
#[cfg(feature = "ready-trace")]
pub fn ready_event_allowed() -> bool {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static EVENTS: AtomicUsize = AtomicUsize::new(0);
    EVENTS.fetch_add(1, Ordering::Relaxed) < 256
}

#[macro_export]
macro_rules! ready_trace {
    ($message:expr) => {{
        #[cfg(feature = "ready-trace")]
        if $crate::diagnostics::ready_event_allowed() { $crate::trace($message); }
        #[cfg(not(feature = "ready-trace"))]
        { let _ = || { let _ = $message; }; }
    }};
}

#[macro_export]
macro_rules! trace {
    ($message:expr) => {{
        #[cfg(feature = "verbose-trace")]
        { $crate::trace($message); }
        // Keep diagnostic expressions type checked and locals marked as used.
        // This closure is never called; it allocates nothing and is erased.
        #[cfg(not(feature = "verbose-trace"))]
        { let _ = || { let _ = $message; }; }
    }};
}

#[cfg(all(test, not(feature = "verbose-trace")))]
mod tests {
    #[test]
    fn disabled_trace_does_not_evaluate_or_allocate() {
        // A no-op function would still evaluate this expression.
        let evaluations = std::cell::Cell::new(0);
        for _ in 0..4_000 {
            crate::trace!({
                evaluations.set(evaluations.get() + 1);
                &format!("four-player swap diagnostic {}", evaluations.get())
            });
        }
        assert_eq!(evaluations.get(), 0);
    }
}
