// AC2: capture never blocks. The audio callback only copies into an overwrite ring; on overflow the oldest samples go,
// the consumer counts them, and one overflow episode is reported once .
use tt_hear::ring::AudioRing;
use std::time::{Duration, Instant};

#[test]
fn push_never_blocks_and_overflow_drops_oldest() {
    let cap = 16_000;
    let (mut tx, mut rx) = AudioRing::with_capacity(cap);
    let t0 = Instant::now();
    // Ten times the capacity with nobody reading: a stalled consumer.
    for i in 0..10 {
        let chunk = vec![i as f32; cap];
        tx.push(&chunk);
    }
    assert!(t0.elapsed() < Duration::from_millis(200), "push waited: {:?}", t0.elapsed());
    let mut out = Vec::new();
    let n = rx.pop_into(&mut out, usize::MAX);
    assert_eq!(n, cap, "the newest capacity worth of samples is kept");
    assert!(out.iter().all(|&x| x == 9.0), "only the newest chunk survives");
    assert_eq!(rx.dropped_samples(), 9 * cap as u64);
}

#[test]
fn one_overflow_episode_is_reported_once() {
    let cap = 1000;
    let (mut tx, mut rx) = AudioRing::with_capacity(cap);
    let mut out = Vec::new();
    tx.push(&vec![0.0; 2500]);
    rx.pop_into(&mut out, usize::MAX);
    assert_eq!(rx.take_overflow_episode(), Some(1500));
    assert_eq!(rx.take_overflow_episode(), None, "reported once");
    tx.push(&vec![0.0; 500]);
    rx.pop_into(&mut out, usize::MAX);
    assert_eq!(rx.take_overflow_episode(), None, "no overflow, no episode");
    tx.push(&vec![0.0; 3000]);
    rx.pop_into(&mut out, usize::MAX);
    assert_eq!(rx.take_overflow_episode(), Some(2000), "a new episode");
    assert_eq!(rx.dropped_samples(), 3500, "total across episodes");
}

#[test]
fn producer_and_consumer_on_two_threads_lose_nothing_when_the_consumer_keeps_up() {
    let (mut tx, mut rx) = AudioRing::with_capacity(48_000);
    let producer = std::thread::spawn(move || {
        for i in 0..200 {
            tx.push(&vec![i as f32; 480]);
            std::thread::sleep(Duration::from_micros(200));
        }
    });
    let mut got = Vec::new();
    while got.len() < 200 * 480 {
        rx.pop_into(&mut got, usize::MAX);
        std::thread::yield_now();
    }
    producer.join().unwrap();
    assert_eq!(rx.dropped_samples(), 0);
    for (k, chunk) in got.chunks(480).enumerate() {
        assert!(chunk.iter().all(|&x| x == k as f32), "chunk {k} intact and in order");
    }
}
