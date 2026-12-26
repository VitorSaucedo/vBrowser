//! Single-instance guard for a persistent profile (ADR 0028).
//!
//! Acquires an exclusive lock on `<profile>/in-use.lock` before opening the
//! database or window. On Unix, the primary instance listens on
//! `<profile>/instance.sock` (inside the mode-0700 profile directory) so later
//! launches forward their command line arguments and exit without starting
//! another Servo process.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, OnceLock};

#[cfg(unix)]
use std::io::{Read as _, Write as _};
#[cfg(unix)]
use std::net::Shutdown;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::thread::JoinHandle;
#[cfg(unix)]
use std::time::Duration;

/// Wire prefix identifying a v1 forwarded argument list.
const MAGIC: &[u8] = b"VB1\0";

/// Single-byte acknowledgment sent once the primary queued the request.
#[cfg(unix)]
const ACK: u8 = b'K';

/// Maximum payload accepted over the local socket (SEG-03).
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// Maximum arguments forwarded in a single invocation (SEG-03).
const MAX_ARGS: usize = 64;

/// Read/write timeout on the local socket so a stuck peer never hangs startup.
#[cfg(unix)]
const IO_TIMEOUT: Duration = Duration::from_secs(2);

/// How many times a secondary instance retries connecting while the primary
/// finishes binding its socket right after acquiring the lock.
#[cfg(unix)]
const CONNECT_ATTEMPTS: usize = 6;

/// Delay between secondary connect attempts.
#[cfg(unix)]
const CONNECT_RETRY_DELAY: Duration = Duration::from_millis(50);

/// Callback that wakes the UI event loop when new addresses arrive.
pub(crate) type WakeFn = Box<dyn Fn() + Send + Sync>;

/// Outcome of trying to claim a persistent profile for this process.
#[derive(Debug)]
pub(crate) enum AcquireOutcome {
    /// This process owns the profile and must keep the server alive until
    /// after the web engine shuts down.
    Primary(InstanceServer),
    /// Another instance owns the profile and accepted our forwarded arguments.
    Forwarded,
    /// Another instance owns the profile, and forwarding failed; starting a
    /// second process would risk corrupting `<profile>/web/`.
    AlreadyRunning(String),
    /// Locking itself failed (for example, an unsupported filesystem); the
    /// browser still starts and reports the warning once logging is up.
    LockError(io::Error),
}

/// Owns the profile lock and, on Unix, the local socket listener.
///
/// Field order matters: `Drop` stops the listener and deletes the socket
/// before `_lock` is released.
pub(crate) struct InstanceServer {
    incoming: Option<Receiver<Vec<String>>>,
    wake: Arc<OnceLock<WakeFn>>,
    listener_warning: Option<String>,
    #[cfg(unix)]
    socket: Option<UnixServer>,
    /// Held open until drop; released only after the socket is gone.
    _lock: File,
}

#[cfg(unix)]
struct UnixServer {
    path: PathBuf,
    stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for InstanceServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstanceServer")
            .field("listening", &self.incoming.is_some())
            .finish_non_exhaustive()
    }
}

impl InstanceServer {
    /// Connects the UI event loop waker so incoming requests trigger a spin.
    pub(crate) fn attach_wake(&self, wake: WakeFn) {
        let _ = self.wake.set(wake);
    }

    /// Logs any non-fatal socket setup warning once Servo installs the logger.
    pub(crate) fn log_warnings(&self) {
        if let Some(warning) = &self.listener_warning {
            tracing::warn!(%warning, "single-instance forwarding unavailable");
        }
    }

    /// Drains every forwarded argument list received since the last call.
    pub(crate) fn take_requests(&self) -> Vec<Vec<String>> {
        let Some(incoming) = &self.incoming else {
            return Vec::new();
        };
        let mut requests = Vec::new();
        while let Ok(args) = incoming.try_recv() {
            requests.push(args);
        }
        requests
    }
}

#[cfg(unix)]
impl Drop for InstanceServer {
    fn drop(&mut self) {
        if let Some(mut socket) = self.socket.take() {
            socket.stopping.store(true, Ordering::Release);
            // Unblock `UnixListener::accept` cleanly.
            let _ = UnixStream::connect(&socket.path);
            if let Some(handle) = socket.thread.take() {
                let _ = handle.join();
            }
            let _ = fs::remove_file(&socket.path);
        }
    }
}

/// Acquires `lock_path`, or forwards `args` to the existing owner via
/// `socket_path` when the lock is already held.
pub(crate) fn acquire(lock_path: &Path, socket_path: &Path, args: &[String]) -> AcquireOutcome {
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
    {
        Ok(file) => file,
        Err(error) => return AcquireOutcome::LockError(error),
    };
    match file.try_lock() {
        Ok(()) => AcquireOutcome::Primary(start_primary(file, socket_path)),
        Err(TryLockError::WouldBlock) => match forward(socket_path, args) {
            Ok(()) => AcquireOutcome::Forwarded,
            Err(error) => AcquireOutcome::AlreadyRunning(error.to_string()),
        },
        Err(TryLockError::Error(error)) => AcquireOutcome::LockError(error),
    }
}

#[cfg(unix)]
fn start_primary(lock: File, socket_path: &Path) -> InstanceServer {
    let wake: Arc<OnceLock<WakeFn>> = Arc::new(OnceLock::new());
    match bind_and_spawn(socket_path, Arc::clone(&wake)) {
        Ok((incoming, socket)) => InstanceServer {
            incoming: Some(incoming),
            wake,
            listener_warning: None,
            socket: Some(socket),
            _lock: lock,
        },
        Err(error) => InstanceServer {
            incoming: None,
            wake,
            listener_warning: Some(error.to_string()),
            socket: None,
            _lock: lock,
        },
    }
}

#[cfg(not(unix))]
fn start_primary(lock: File, _socket_path: &Path) -> InstanceServer {
    InstanceServer {
        incoming: None,
        wake: Arc::new(OnceLock::new()),
        listener_warning: None,
        _lock: lock,
    }
}

#[cfg(unix)]
fn bind_and_spawn(
    socket_path: &Path,
    wake: Arc<OnceLock<WakeFn>>,
) -> io::Result<(Receiver<Vec<String>>, UnixServer)> {
    // We hold `in-use.lock`, so any existing socket file is stale from a crash.
    if let Err(error) = fs::remove_file(socket_path)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error);
    }
    let listener = UnixListener::bind(socket_path)?;
    let stopping = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = mpsc::channel();
    let thread_stopping = Arc::clone(&stopping);
    let handle = std::thread::Builder::new()
        .name("instance-ipc".to_owned())
        .spawn(move || {
            for stream in listener.incoming() {
                if thread_stopping.load(Ordering::Acquire) {
                    break;
                }
                let Ok(mut stream) = stream else {
                    continue;
                };
                if let Some(args) = read_request(&mut stream) {
                    if sender.send(args).is_err() {
                        break;
                    }
                    // Acknowledge only after queuing so callers observe the
                    // request as soon as forwarding returns.
                    let _ = stream.write_all(&[ACK]);
                    if let Some(wake) = wake.get() {
                        wake();
                    }
                }
            }
        })?;
    let server = UnixServer {
        path: socket_path.to_owned(),
        stopping,
        thread: Some(handle),
    };
    Ok((receiver, server))
}

#[cfg(unix)]
fn read_request(stream: &mut UnixStream) -> Option<Vec<String>> {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let mut bytes = Vec::new();
    let limit = (MAX_MESSAGE_BYTES + 1) as u64;
    if std::io::Read::by_ref(stream)
        .take(limit)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return None;
    }
    decode_message(&bytes)
}

#[cfg(unix)]
fn forward(socket_path: &Path, args: &[String]) -> io::Result<()> {
    let payload = encode_message(args);
    let mut last_error = None;
    for attempt in 0..CONNECT_ATTEMPTS {
        match UnixStream::connect(socket_path) {
            Ok(mut stream) => {
                stream.set_read_timeout(Some(IO_TIMEOUT))?;
                stream.set_write_timeout(Some(IO_TIMEOUT))?;
                stream.write_all(&payload)?;
                stream.shutdown(Shutdown::Write)?;
                let mut ack = [0u8; 1];
                stream.read_exact(&mut ack)?;
                return if ack == [ACK] {
                    Ok(())
                } else {
                    Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "unexpected response from running instance",
                    ))
                };
            }
            Err(error) => {
                let retryable = matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                );
                last_error = Some(error);
                if retryable && attempt + 1 < CONNECT_ATTEMPTS {
                    std::thread::sleep(CONNECT_RETRY_DELAY);
                } else {
                    break;
                }
            }
        }
    }
    Err(last_error
        .unwrap_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "could not connect")))
}

#[cfg(not(unix))]
fn forward(_socket_path: &Path, _args: &[String]) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "another Vbrowser instance is already using this profile",
    ))
}

/// Encodes non-option arguments into a bounded `VB1\0` NUL-delimited payload.
fn encode_message(args: &[String]) -> Vec<u8> {
    let mut out = Vec::from(MAGIC);
    let mut count = 0;
    for arg in args {
        if count >= MAX_ARGS {
            break;
        }
        let trimmed = arg.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains('\0') {
            continue;
        }
        if out.len() + trimmed.len() + 1 > MAX_MESSAGE_BYTES {
            break;
        }
        out.extend_from_slice(trimmed.as_bytes());
        out.push(0);
        count += 1;
    }
    out
}

/// Parses a `VB1\0` payload received over the local socket; returns `None`
/// for malformed, truncated or oversized messages (SEG-03).
fn decode_message(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() > MAX_MESSAGE_BYTES {
        return None;
    }
    let rest = bytes.strip_prefix(MAGIC)?;
    if rest.is_empty() {
        return Some(Vec::new());
    }
    let body = rest.strip_suffix(&[0])?;
    let mut args = Vec::new();
    for part in body.split(|&byte| byte == 0) {
        if args.len() >= MAX_ARGS {
            break;
        }
        let text = std::str::from_utf8(part).ok()?.trim();
        if !text.is_empty() && !text.starts_with('-') {
            args.push(text.to_owned());
        }
    }
    Some(args)
}

#[cfg(test)]
#[path = "instance_tests.rs"]
mod tests;
