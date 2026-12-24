//! A stand-in for `tt-hear` in tests: prints a scripted stream. `--script FILE`; each line is printed verbatim except the
//! directives `#sleep <ms>`, `#exit <code>`, `#ignore-stop` and `#wait-stop`.

use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::time::Duration;

fn main() {
    let mut args = std::env::args().skip(1);
    let script = match (args.next().as_deref(), args.next()) {
        (Some("--script"), Some(path)) => std::fs::read_to_string(path).expect("readable script"),
        _ => panic!("usage: fake_hear --script <file>"),
    };
    let (tx, stop) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if !matches!(&line, Ok(l) if !l.contains("\"stop\"")) {
                break;
            }
        }
        let _ = tx.send(());
    });
    let mut ignore_stop = false;
    let mut out = std::io::stdout().lock();
    for line in script.lines() {
        match line.split_once(' ').unwrap_or((line, "")) {
            ("#sleep", ms) => std::thread::sleep(Duration::from_millis(ms.parse().expect("milliseconds"))),
            ("#exit", code) => std::process::exit(code.parse().expect("exit code")),
            ("#ignore-stop", _) => ignore_stop = true,
            ("#wait-stop", _) => {
                if ignore_stop || stop.recv().is_err() {
                    std::thread::sleep(Duration::from_secs(60));
                }
            }
            _ => {
                if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
                    return;
                }
            }
        }
    }
}
