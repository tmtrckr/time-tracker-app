// AC3: a source whose device changes or disappears reopens on the new one within 3 s; the other source is never
// touched. The supervisor is generic over DeviceApi, so a fake stands in for the real devices.
use tt_hear::device::{DeviceApi, DeviceEvent, Supervisor, Watchdog, POLL_MS};
use tt_capture_proto::Source;

#[derive(Default)]
struct FakeApi {
    default: Option<String>,
    fail_opens: u32,
    opened: Vec<String>,
}

impl DeviceApi for FakeApi {
    fn default_id(&mut self, _source: Source) -> Option<String> {
        self.default.clone()
    }
    fn open(&mut self, _source: Source, id: &str) -> Result<(), String> {
        if self.fail_opens > 0 {
            self.fail_opens -= 1;
            return Err("busy".into());
        }
        self.opened.push(id.to_string());
        Ok(())
    }
}

fn run(sup: &mut Supervisor, api: &mut FakeApi, from_ms: u64, to_ms: u64) -> Vec<(u64, DeviceEvent)> {
    let mut events = Vec::new();
    let mut t = from_ms;
    while t <= to_ms {
        if let Some(e) = sup.tick(api, t) {
            events.push((t, e));
        }
        t += 50;
    }
    events
}

#[test]
fn poll_is_fast_enough_for_three_seconds() {
    assert!(POLL_MS <= 1000);
}

#[test]
fn reopens_on_default_change() {
    let mut api = FakeApi { default: Some("headset".into()), ..Default::default() };
    let mut sup = Supervisor::new(Source::Mic);
    let first = run(&mut sup, &mut api, 0, 100);
    assert!(first.iter().any(|(_, e)| *e == DeviceEvent::Opened("headset".into())));

    api.default = Some("laptop-mic".into());
    api.fail_opens = 2; // the new device is busy for a moment
    let after = run(&mut sup, &mut api, 1000, 5000);
    let reopening = after.iter().find(|(_, e)| *e == DeviceEvent::Reopening).expect("reported reopening");
    let opened = after
        .iter()
        .find(|(_, e)| *e == DeviceEvent::Opened("laptop-mic".into()))
        .expect("reopened on the new default");
    assert!(opened.0 - 1000 <= 3000, "within 3 s of the change: {} ms", opened.0 - 1000);
    assert!(reopening.0 <= opened.0);
    assert_eq!(api.opened, vec!["headset".to_string(), "laptop-mic".to_string()]);
}

#[test]
fn device_invalidated_error_reopens_even_if_default_is_unchanged() {
    let mut api = FakeApi { default: Some("speakers".into()), ..Default::default() };
    let mut sup = Supervisor::new(Source::System);
    run(&mut sup, &mut api, 0, 100);
    sup.invalidated();
    let after = run(&mut sup, &mut api, 200, 3200);
    assert!(after.iter().any(|(_, e)| *e == DeviceEvent::Opened("speakers".into())));
}

#[test]
fn no_default_device_is_unavailable_until_one_appears() {
    let mut api = FakeApi::default();
    let mut sup = Supervisor::new(Source::Mic);
    let none = run(&mut sup, &mut api, 0, 2000);
    assert!(none.iter().any(|(_, e)| *e == DeviceEvent::Unavailable));
    api.default = Some("usb-mic".into());
    let later = run(&mut sup, &mut api, 2050, 5050);
    assert!(later.iter().any(|(_, e)| *e == DeviceEvent::Opened("usb-mic".into())));
}

#[test]
fn other_source_is_untouched() {
    let mut mic_api = FakeApi { default: Some("headset".into()), ..Default::default() };
    let mut sys_api = FakeApi { default: Some("speakers".into()), ..Default::default() };
    let mut mic = Supervisor::new(Source::Mic);
    let mut sys = Supervisor::new(Source::System);
    run(&mut mic, &mut mic_api, 0, 100);
    run(&mut sys, &mut sys_api, 0, 100);
    mic_api.default = Some("laptop-mic".into());
    run(&mut mic, &mut mic_api, 200, 3200);
    let sys_events = run(&mut sys, &mut sys_api, 200, 3200);
    assert!(sys_events.is_empty(), "system saw {sys_events:?}");
    assert_eq!(sys_api.opened, vec!["speakers".to_string()]);
}

#[test]
fn missing_system_leaves_mic_open() {
    // One API for both sources, as in the sidecar: there is a microphone and no output device (or no loopback for it).
    struct MicOnly;
    impl DeviceApi for MicOnly {
        fn default_id(&mut self, source: Source) -> Option<String> {
            (source == Source::Mic).then(|| "mic".to_string())
        }
        fn open(&mut self, _source: Source, _id: &str) -> Result<(), String> {
            Ok(())
        }
    }
    let mut mic = Supervisor::new(Source::Mic);
    let mut system = Supervisor::new(Source::System);
    let (mut mic_events, mut system_events) = (Vec::new(), Vec::new());
    for t in (0..3000).step_by(50) {
        mic_events.extend(mic.tick(&mut MicOnly, t));
        system_events.extend(system.tick(&mut MicOnly, t));
    }
    assert_eq!(mic_events, vec![DeviceEvent::Opened("mic".into())]);
    assert_eq!(system_events, vec![DeviceEvent::Unavailable], "reported once, then retried quietly");
}

#[test]
fn watchdog_waits_longer_for_the_first_callback() {
    let mut silent = Watchdog::opened(0);
    assert!(!silent.stalled(0, 9_999));
    assert!(silent.stalled(0, 10_000));
    let mut running = Watchdog::opened(0);
    assert!(!running.stalled(1, 100));
    assert!(!running.stalled(2, 4_000));
    assert!(!running.stalled(2, 8_999));
    assert!(running.stalled(2, 9_000));
}
