//! When somebody was last heard speaking. Capture writes it, the tracker reads it: speech counts as activity.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

#[derive(Debug)]
pub struct SpeechSignal {
    /// The "count speech as activity" setting.
    counted: AtomicBool,
    last_ms: AtomicI64,
    first_ms: AtomicI64,
}

impl Default for SpeechSignal {
    fn default() -> Self {
        SpeechSignal { counted: AtomicBool::new(true), last_ms: AtomicI64::new(0), first_ms: AtomicI64::new(0) }
    }
}

impl SpeechSignal {
    pub fn set_counted(&self, counted: bool) {
        self.counted.store(counted, Ordering::SeqCst);
        if !counted {
            self.clear();
        }
    }

    pub fn note(&self, at_ms: i64) {
        if self.counted.load(Ordering::SeqCst) {
            // Only the first note since `rearm` sets `first_ms`.
            let _ = self.first_ms.compare_exchange(0, at_ms, Ordering::SeqCst, Ordering::SeqCst);
            self.last_ms.fetch_max(at_ms, Ordering::SeqCst);
        }
    }

    /// An idle period begins: the next speech is the one that may end it.
    pub fn rearm(&self) {
        self.first_ms.store(0, Ordering::SeqCst);
    }

    /// Capture stopped: what it heard no longer counts.
    pub fn clear(&self) {
        self.last_ms.store(0, Ordering::SeqCst);
        self.first_ms.store(0, Ordering::SeqCst);
    }

    /// `(last, first since rearm)` in epoch seconds; `None` when nothing counts.
    pub fn read(&self) -> Option<(i64, i64)> {
        let last = self.last_ms.load(Ordering::SeqCst);
        if last == 0 {
            return None;
        }
        let first = self.first_ms.load(Ordering::SeqCst);
        Some((last / 1000, if first == 0 { last / 1000 } else { first / 1000 }))
    }
}
