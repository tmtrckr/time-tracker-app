//! A source whose device changes or disappears reopens within 3 s; the other source is never touched (AC3). The
//! supervisor is a state machine over a `DeviceApi`, driven by `tick(now_ms)`, so a fake API tests it and the real one
//! (capture.rs) plugs in unchanged.
use tt_capture_proto::Source;

/// How often the default endpoint id is looked at while a device is open.
pub const POLL_MS: u64 = 500;
/// Waits between failed attempts to open a device: 250 ms, 500 ms, then 1 s each.
const RETRY_MS: [u64; 3] = [250, 500, 1000];

pub trait DeviceApi {
    /// The id of the endpoint this source should be on now (the chosen device, else the default), or `None` when there is none.
    fn default_id(&mut self, source: Source) -> Option<String>;
    fn open(&mut self, source: Source, id: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    Opened(String),
    /// The open device went away or was replaced; a new one is being opened.
    Reopening,
    /// There is no default device (or it will not open); retrying.
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Announced {
    Nothing,
    Reopening,
    Unavailable,
}

enum State {
    /// Never opened yet.
    Start,
    Open(String),
    Retry { next_try: u64, attempt: usize, announced: Announced },
}

pub struct Supervisor {
    source: Source,
    state: State,
    next_poll: u64,
    invalidated: bool,
}

impl Supervisor {
    pub fn new(source: Source) -> Self {
        Supervisor { source, state: State::Start, next_poll: 0, invalidated: false }
    }

    /// The stream reported that its device is gone (an unplugged device, a stalled stream), even if the default id did not change.
    pub fn invalidated(&mut self) {
        self.invalidated = true;
    }

    pub fn tick(&mut self, api: &mut impl DeviceApi, now_ms: u64) -> Option<DeviceEvent> {
        match &self.state {
            State::Start => self.try_open(api, now_ms, 0, Announced::Nothing),
            State::Open(current) => {
                if self.invalidated {
                    self.invalidated = false;
                    self.state = State::Retry { next_try: now_ms, attempt: 0, announced: Announced::Reopening };
                    return Some(DeviceEvent::Reopening);
                }
                if now_ms < self.next_poll {
                    return None;
                }
                self.next_poll = now_ms + POLL_MS;
                match api.default_id(self.source) {
                    Some(id) if &id != current => {
                        self.state = State::Retry { next_try: now_ms, attempt: 0, announced: Announced::Reopening };
                        Some(DeviceEvent::Reopening)
                    }
                    None => {
                        self.state = State::Retry { next_try: now_ms + POLL_MS, attempt: 0, announced: Announced::Unavailable };
                        Some(DeviceEvent::Unavailable)
                    }
                    _ => None,
                }
            }
            &State::Retry { next_try, attempt, announced } => {
                if now_ms < next_try {
                    return None;
                }
                self.try_open(api, now_ms, attempt, announced)
            }
        }
    }

    // Look at the default and try to open it; the event says what changed since the last report.
    fn try_open(&mut self, api: &mut impl DeviceApi, now_ms: u64, attempt: usize, announced: Announced) -> Option<DeviceEvent> {
        let Some(id) = api.default_id(self.source) else {
            self.state = State::Retry { next_try: now_ms + POLL_MS, attempt, announced: Announced::Unavailable };
            return (announced != Announced::Unavailable).then_some(DeviceEvent::Unavailable);
        };
        match api.open(self.source, &id) {
            Ok(()) => {
                self.state = State::Open(id.clone());
                self.next_poll = now_ms + POLL_MS;
                Some(DeviceEvent::Opened(id))
            }
            Err(_) => {
                let wait = RETRY_MS[attempt.min(RETRY_MS.len() - 1)];
                // A failed first open reads as "unavailable"; a failed reopen was already reported as "reopening".
                let (now_announced, event) = match announced {
                    Announced::Nothing => (Announced::Unavailable, Some(DeviceEvent::Unavailable)),
                    other => (other, None),
                };
                self.state = State::Retry { next_try: now_ms + wait, attempt: attempt + 1, announced: now_announced };
                event
            }
        }
    }
}

/// A microphone that opened but delivers nothing is stuck: this long without a callback after opening...
const FIRST_CALLBACK_MS: u64 = 10_000;
/// ...and this long once it has been delivering.
const STALLED_MS: u64 = 5_000;

/// Watches a stream's callback counter. Not for loopback, which is silent by design while nothing plays.
pub struct Watchdog {
    changed_ms: u64,
    count: u64,
}

impl Watchdog {
    pub fn opened(now_ms: u64) -> Self {
        Watchdog { changed_ms: now_ms, count: 0 }
    }

    /// `count`: callbacks seen since the stream opened. True when the stream should be reopened.
    pub fn stalled(&mut self, count: u64, now_ms: u64) -> bool {
        if count != self.count {
            self.count = count;
            self.changed_ms = now_ms;
            return false;
        }
        let limit = if count == 0 { FIRST_CALLBACK_MS } else { STALLED_MS };
        now_ms.saturating_sub(self.changed_ms) >= limit
    }
}
