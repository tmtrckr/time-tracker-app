//! Saved phrase audio. The sidecar writes `<started_at_ms>-<source>.wav`, matching a segment's `started_at_ms` and
//! source; the host only ever deletes, and only files named like that.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use tt_capture_proto::Source;

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("audio")
}

fn recording(name: &str) -> Option<(i64, Source)> {
    let (ms, source) = name.strip_suffix(".wav")?.split_once('-')?;
    Some((ms.parse().ok()?, Source::parse(source)?))
}

/// Deletes the recordings `doomed` picks. One that cannot be deleted does not spare the rest; the first failure is
/// returned.
pub fn delete(dir: &Path, mut doomed: impl FnMut(i64, Source) -> bool) -> std::io::Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    let mut outcome = Ok(());
    for entry in entries {
        let entry = entry?;
        if entry.file_name().to_str().and_then(recording).is_some_and(|(at, source)| doomed(at, source)) {
            match std::fs::remove_file(entry.path()) {
                Err(e) if e.kind() != ErrorKind::NotFound => outcome = outcome.and(Err(e)),
                _ => {}
            }
        }
    }
    outcome
}

/// Deletes the recording of one phrase, if there is one.
pub fn remove(dir: &Path, started_at_ms: i64, source: Source) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(format!("{started_at_ms}-{}.wav", source.as_str()))) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_stuck_recording_does_not_spare_the_others() {
        let dir = std::env::temp_dir().join(format!("tt-audio-stuck-{}", std::process::id()));
        // A directory with a recording's name: `remove_file` refuses it on every platform.
        let names: Vec<_> = (1..=5).map(|at| dir.join(format!("{at}-mic.wav"))).collect();
        std::fs::create_dir_all(&names[2]).unwrap();
        for file in names.iter().enumerate().filter(|(i, _)| *i != 2).map(|(_, f)| f) {
            std::fs::write(file, b"x").unwrap();
        }
        assert!(delete(&dir, |_, _| true).is_err());
        assert_eq!(names.iter().filter(|f| f.exists()).collect::<Vec<_>>(), [&names[2]]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deletes_only_recordings_it_is_told_to() {
        let dir = std::env::temp_dir().join(format!("tt-audio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["100-mic.wav", "200-system.wav", "300-mic.wav", "100-mic.txt", "100-other.wav", "notes.wav"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        delete(&dir, |at, _| at <= 200).unwrap();
        let left = || {
            let mut names: Vec<_> =
                std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        assert_eq!(left(), ["100-mic.txt", "100-other.wav", "300-mic.wav", "notes.wav"]);
        remove(&dir, 300, Source::System).unwrap(); // another source: not this file
        remove(&dir, 300, Source::Mic).unwrap();
        assert_eq!(left(), ["100-mic.txt", "100-other.wav", "notes.wav"]);
        std::fs::remove_dir_all(&dir).unwrap();
        delete(&dir, |_, _| true).unwrap(); // nothing was ever saved
    }
}
