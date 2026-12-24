//! The overwrite ring between a capture callback and its consumer . `push` never waits, takes no
//! lock and never allocates: when the consumer is behind, the oldest samples are overwritten. The consumer notices the lap,
//! skips to the newest `capacity` samples, counts what it lost, and reports one overflow episode once.
//!
//! One producer, one consumer, safe code only: slots are atomics. The producer announces how far it is about to write
//! (`reserved`) before touching a slot and publishes it (`committed`) after; the consumer discards whatever it copied
//! that the producer may have overwritten meanwhile (the same shape as a seqlock).
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

struct Shared {
    slots: Box<[AtomicU32]>,
    cap: u64,
    /// Total samples the producer has started to write.
    reserved: AtomicU64,
    /// Total samples the producer has finished writing.
    committed: AtomicU64,
    /// Total samples the consumer has taken (or skipped).
    read: AtomicU64,
    closed: AtomicBool,
}

pub struct AudioRing;

impl AudioRing {
    pub fn with_capacity(capacity: usize) -> (Producer, Consumer) {
        let cap = capacity.max(1);
        let shared = Arc::new(Shared {
            slots: (0..cap).map(|_| AtomicU32::new(0)).collect::<Vec<_>>().into_boxed_slice(),
            cap: cap as u64,
            reserved: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            read: AtomicU64::new(0),
            closed: AtomicBool::new(false),
        });
        (Producer { shared: shared.clone(), write: 0 }, Consumer { shared, read: 0, dropped: 0, episode: 0 })
    }
}

pub struct Producer {
    shared: Arc<Shared>,
    write: u64,
}

impl Producer {
    /// Copies `samples` in. Never blocks. When more than `capacity` samples arrive before the consumer reads, the oldest are lost.
    pub fn push(&mut self, samples: &[f32]) {
        self.push_iter(samples.iter().copied());
    }

    /// `push` for samples that are converted on the way in, so the audio callback needs no scratch buffer.
    pub fn push_iter(&mut self, samples: impl ExactSizeIterator<Item = f32>) {
        let s = &*self.shared;
        let len = samples.len();
        let skip = len.saturating_sub(s.cap as usize); // only the newest `cap` can survive anyway
        let total = self.write + len as u64;
        s.reserved.store(total, Ordering::Relaxed);
        fence(Ordering::Release);
        for (i, sample) in samples.enumerate().skip(skip) {
            let pos = self.write + i as u64;
            s.slots[(pos % s.cap) as usize].store(sample.to_bits(), Ordering::Relaxed);
        }
        self.write = total;
        s.committed.store(total, Ordering::Release);
    }

    /// Samples written and not yet taken, at most the capacity.
    pub fn queued(&self) -> usize {
        (self.write - self.shared.read.load(Ordering::Acquire)).min(self.shared.cap) as usize
    }

    pub fn capacity(&self) -> usize {
        self.shared.cap as usize
    }
}

impl Drop for Producer {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Release);
    }
}

pub struct Consumer {
    shared: Arc<Shared>,
    read: u64,
    dropped: u64,
    episode: u64,
}

impl Consumer {
    /// Appends up to `max` samples to `out` and returns how many it appended.
    pub fn pop_into(&mut self, out: &mut Vec<f32>, max: usize) -> usize {
        let shared = Arc::clone(&self.shared);
        let s = &*shared;
        let committed = s.committed.load(Ordering::Acquire);
        if committed - self.read > s.cap {
            // The producer lapped us: keep the newest `cap`, count the rest.
            let lost = committed - s.cap - self.read;
            self.lose(lost);
            self.read = committed - s.cap;
        }
        let n = ((committed - self.read) as usize).min(max);
        let base = out.len();
        out.extend((0..n as u64).map(|i| f32::from_bits(s.slots[((self.read + i) % s.cap) as usize].load(Ordering::Relaxed))));
        fence(Ordering::Acquire);
        // Anything older than `reserved - cap` may have been overwritten while we copied: discard it.
        let first_valid = s.reserved.load(Ordering::Relaxed).saturating_sub(s.cap);
        if first_valid > self.read {
            let bad = ((first_valid - self.read) as usize).min(n);
            out.drain(base..base + bad);
            self.lose(bad as u64);
        }
        self.read += n as u64;
        s.read.store(self.read, Ordering::Release);
        out.len() - base
    }

    fn lose(&mut self, samples: u64) {
        self.dropped += samples;
        self.episode += samples;
    }

    /// Total samples lost to overflow since the ring was made.
    pub fn dropped_samples(&self) -> u64 {
        self.dropped
    }

    /// The samples lost since the last call, once per episode; `None` when nothing was lost.
    pub fn take_overflow_episode(&mut self) -> Option<u64> {
        (self.episode > 0).then(|| std::mem::take(&mut self.episode))
    }

    /// The producer is gone and everything it wrote has been taken.
    pub fn finished(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire) && self.shared.committed.load(Ordering::Acquire) == self.read
    }
}
