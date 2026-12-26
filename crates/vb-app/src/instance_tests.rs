use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use super::*;

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, AtomicOrdering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vb-app-instance-{}-{n}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn lock_path(&self) -> PathBuf {
        self.0.join("in-use.lock")
    }

    fn socket_path(&self) -> PathBuf {
        self.0.join("instance.sock")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn message_round_trips_and_skips_options_and_blanks() {
    let encoded = encode_message(&strings(&[
        "--temporary-profile",
        " ",
        "https://servo.org",
        "rust lang",
        "-x",
    ]));
    assert_eq!(
        decode_message(&encoded),
        Some(strings(&["https://servo.org", "rust lang"]))
    );
}

#[test]
fn empty_argument_list_encodes_as_focus_only_request() {
    let encoded = encode_message(&strings(&["--unknown", "   "]));
    assert_eq!(encoded, MAGIC);
    assert_eq!(decode_message(&encoded), Some(Vec::new()));
}

#[test]
fn malformed_truncated_and_oversized_messages_are_rejected() {
    assert_eq!(decode_message(b""), None);
    assert_eq!(decode_message(b"VB2\0"), None);
    // Missing trailing NUL terminator.
    assert_eq!(decode_message(b"VB1\0https://servo.org"), None);
    // Invalid UTF-8.
    assert_eq!(decode_message(b"VB1\0\xff\0"), None);
    // Oversized payload.
    let mut big = Vec::from(MAGIC);
    big.resize(MAX_MESSAGE_BYTES + 1, b'a');
    big.push(0);
    assert_eq!(decode_message(&big), None);
}

#[test]
fn encoding_and_decoding_cap_argument_count() {
    let many: Vec<String> = (0..MAX_ARGS + 10)
        .map(|i| format!("https://{i}.example/"))
        .collect();
    let encoded = encode_message(&many);
    let decoded = decode_message(&encoded).unwrap();
    assert_eq!(decoded.len(), MAX_ARGS);
}

#[cfg(unix)]
#[test]
fn second_instance_forwards_arguments_and_wakes_primary() {
    let scratch = Scratch::new("forward");
    let AcquireOutcome::Primary(server) =
        acquire(&scratch.lock_path(), &scratch.socket_path(), &[])
    else {
        panic!("expected primary instance");
    };
    let (woke_tx, woke_rx) = mpsc::channel();
    let woke_tx = Arc::new(std::sync::Mutex::new(woke_tx));
    server.attach_wake(Box::new(move || {
        if let Ok(tx) = woke_tx.lock() {
            let _ = tx.send(());
        }
    }));

    let second = acquire(
        &scratch.lock_path(),
        &scratch.socket_path(),
        &strings(&["https://servo.org", "https://rust-lang.org"]),
    );
    assert!(matches!(second, AcquireOutcome::Forwarded));
    woke_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("primary should be woken");
    assert_eq!(
        server.take_requests(),
        vec![strings(&["https://servo.org", "https://rust-lang.org"])]
    );
    assert!(server.take_requests().is_empty());

    // Dropping the primary removes the socket and frees the lock.
    drop(server);
    assert!(!scratch.socket_path().exists());
    let next = acquire(&scratch.lock_path(), &scratch.socket_path(), &[]);
    assert!(matches!(next, AcquireOutcome::Primary(_)));
}

#[cfg(unix)]
#[test]
fn stale_socket_from_a_crash_is_replaced_when_lock_is_free() {
    let scratch = Scratch::new("stale");
    fs::write(scratch.socket_path(), b"stale").unwrap();
    let AcquireOutcome::Primary(server) =
        acquire(&scratch.lock_path(), &scratch.socket_path(), &[])
    else {
        panic!("expected primary to replace stale socket");
    };
    let second = acquire(
        &scratch.lock_path(),
        &scratch.socket_path(),
        &strings(&["https://example.com"]),
    );
    assert!(matches!(second, AcquireOutcome::Forwarded));
    assert_eq!(
        server.take_requests(),
        vec![strings(&["https://example.com"])]
    );
}

#[cfg(unix)]
#[test]
fn locked_profile_without_listening_socket_refuses_second_instance() {
    let scratch = Scratch::new("locked-only");
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(scratch.lock_path())
        .unwrap();
    lock.try_lock().unwrap();
    let second = acquire(
        &scratch.lock_path(),
        &scratch.socket_path(),
        &strings(&["https://example.com"]),
    );
    assert!(matches!(second, AcquireOutcome::AlreadyRunning(_)));
    drop(lock);
}
