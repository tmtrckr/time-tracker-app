//! The queue between segmentation and the single transcription worker (AC6): when more than `max_ms` of audio waits, the
//! oldest queued items are dropped so the transcript catches up instead of lagging further behind.
use tt_capture_proto::Source;
use std::collections::VecDeque;

pub struct Backlog<T> {
    max_ms: u64,
    queued_ms: u64,
    items: VecDeque<(T, u64, Source)>,
}

impl<T> Backlog<T> {
    pub fn new(max_ms: u64) -> Self {
        Backlog { max_ms, queued_ms: 0, items: VecDeque::new() }
    }

    /// Queues `item` (`ms` of audio from `source`). Returns the oldest items it pushed out, as (source, ms). The new item is never dropped.
    pub fn push(&mut self, item: T, ms: u64, source: Source) -> Vec<(Source, u64)> {
        self.items.push_back((item, ms, source));
        self.queued_ms += ms;
        let mut dropped = Vec::new();
        while self.queued_ms > self.max_ms && self.items.len() > 1 {
            if let Some((_, old_ms, old_source)) = self.items.pop_front() {
                self.queued_ms -= old_ms;
                dropped.push((old_source, old_ms));
            }
        }
        dropped
    }

    pub fn pop(&mut self) -> Option<T> {
        let (item, ms, _) = self.items.pop_front()?;
        self.queued_ms -= ms;
        Some(item)
    }

    pub fn queued_ms(&self) -> u64 {
        self.queued_ms
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
