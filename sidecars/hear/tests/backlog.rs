// AC6: when more audio waits than the cap (10 min in `main.rs`; small here), the oldest queued segments are skipped and
// reported, so the transcript catches up instead of lagging further behind (tech plan H19).
use tt_hear::backlog::Backlog;
use tt_capture_proto::Source;

#[test]
fn backlog_over_30s_drops_oldest_and_reports_ms() {
    let mut b: Backlog<u32> = Backlog::new(30_000);
    assert!(b.push(1, 8000, Source::Mic).is_empty());
    assert!(b.push(2, 8000, Source::System).is_empty());
    assert!(b.push(3, 8000, Source::Mic).is_empty());
    assert_eq!(b.queued_ms(), 24_000);
    let dropped = b.push(4, 8000, Source::System);
    assert_eq!(dropped, vec![(Source::Mic, 8000)], "the oldest goes, with its source and length");
    assert_eq!(b.queued_ms(), 24_000);
    assert_eq!(b.pop(), Some(2), "first in, first out");
    assert_eq!(b.pop(), Some(3));
    assert_eq!(b.pop(), Some(4));
    assert_eq!(b.pop(), None);
    assert_eq!(b.queued_ms(), 0);
}

#[test]
fn exactly_30s_is_kept() {
    let mut b: Backlog<u32> = Backlog::new(30_000);
    for i in 0..3 {
        assert!(b.push(i, 10_000, Source::Mic).is_empty());
    }
    assert_eq!(b.queued_ms(), 30_000);
}

#[test]
fn one_long_segment_drops_several_old_ones() {
    let mut b: Backlog<u32> = Backlog::new(30_000);
    for i in 0..6 {
        b.push(i, 5000, Source::System);
    }
    let dropped = b.push(99, 8000, Source::Mic);
    assert_eq!(dropped.len(), 2);
    assert!(b.queued_ms() <= 30_000);
    assert_eq!(b.pop(), Some(2));
}
