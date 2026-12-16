//! Local socket transport for the bridge inside the running app.
//!
//! The app owns the `Editor`, so the socket threads never touch it: each
//! connection thread reads one JSON-RPC line, hands it to the app as a
//! [`Request`], and waits for the app's answer, which the app produces between
//! frames on its own thread. `operandi-mcp --attach` forwards an MCP client's
//! stdio to this socket, so clients keep one launch command.
//!
//! A Unix domain socket, on Windows too (AF_UNIX, Windows 10 1803 and
//! later), that only the user running the app may connect to
//! ([`crate::socket_access`]): nothing on the network can reach it, and
//! other users on the machine can't either.
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The socket types: std's on macOS and Linux; on Windows the
/// `uds_windows` crate's, which mirror them over Windows' own AF_UNIX.
#[cfg(unix)]
pub use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(windows)]
pub use uds_windows::{UnixListener, UnixStream};

/// Open client streams by connection number, so `Drop` can close them.
type Connections = Arc<Mutex<Vec<(u64, UnixStream)>>>;

/// Where the app listens unless `OPERANDI_MCP_SOCKET` says otherwise. On
/// macOS the temp dir is per user, which keeps the path short (socket paths
/// are limited to about 100 bytes).
pub fn default_socket_path() -> PathBuf {
    socket_override().unwrap_or_else(default_base)
}

/// `OPERANDI_MCP_SOCKET`, when set: that exact address and no other.
pub fn socket_override() -> Option<PathBuf> {
    std::env::var_os("OPERANDI_MCP_SOCKET")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The first copy's address; later copies number theirs from it
/// ([`numbered_socket_path`]).
pub fn default_base() -> PathBuf {
    std::env::temp_dir().join("operandi-mcp.sock")
}

/// How many copies of the app can serve at once, each at its own numbered
/// address. Far more than anyone runs; it bounds the search.
pub const MAX_SERVERS: u32 = 16;

/// The address copy `number` of the app uses: `base` itself for 1, then
/// `<stem>-<number>.<extension>` (`operandi-mcp-2.sock`).
pub fn numbered_socket_path(base: &Path, number: u32) -> PathBuf {
    if number <= 1 {
        return base.to_owned();
    }
    let stem = base.file_stem().unwrap_or_default().to_string_lossy();
    let name = match base.extension() {
        Some(ext) => format!("{stem}-{number}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{number}"),
    };
    base.with_file_name(name)
}

/// A server that's running at one of `base`'s numbered addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub number: u32,
    pub path: PathBuf,
    /// The serving process, when it wrote one.
    pub pid: Option<u32>,
}

/// The servers running at `base`'s numbered addresses, lowest first. A
/// server is running while its lock is held (see [`Server::start`]).
pub fn running(base: &Path) -> Vec<Running> {
    (1..=MAX_SERVERS)
        .filter_map(|number| {
            let path = numbered_socket_path(base, number);
            let lock = std::fs::File::open(lock_path(&path)).ok()?;
            match lock.try_lock_shared() {
                Err(std::fs::TryLockError::WouldBlock) => {}
                _ => return None,
            }
            let pid = std::fs::read_to_string(pid_path(&path))
                .ok()
                .and_then(|s| s.trim().parse().ok());
            Some(Running { number, path, pid })
        })
        .collect()
}

/// Why a start failed: the address is someone else's, or something else.
enum StartError {
    Busy(String),
    Other(String),
}
impl StartError {
    fn into_message(self) -> String {
        match self {
            Self::Busy(e) | Self::Other(e) => e,
        }
    }
}

fn lock_path(socket: &Path) -> PathBuf {
    suffixed(socket, ".lock")
}

/// Where the serving process id is kept, for `--list`: the lock file itself
/// on macOS and Linux. Windows file locks are mandatory (no other handle
/// can read a locked file), so there it is `<socket>.pid` beside it.
fn pid_path(socket: &Path) -> PathBuf {
    if cfg!(windows) {
        suffixed(socket, ".pid")
    } else {
        lock_path(socket)
    }
}

fn suffixed(socket: &Path, suffix: &str) -> PathBuf {
    let mut name = socket.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// One JSON-RPC line from a client, waiting for the app's answer.
pub struct Request {
    pub line: String,
    reply: Sender<Option<String>>,
}
impl Request {
    /// Send the answer (`None` for a notification, which gets no reply).
    pub fn respond(self, response: Option<serde_json::Value>) {
        let _ = self.reply.send(response.map(|v| v.to_string()));
    }
}

/// A listening socket. Dropping it stops listening, ends open connections and
/// removes the socket file.
pub struct Server {
    /// Held while serving; see [`Server::start`].
    _lock: std::fs::File,
    path: PathBuf,
    number: u32,
    requests: Receiver<Request>,
    stop: Arc<AtomicBool>,
    connections: Connections,
}

impl Server {
    /// Listen at `path`. `wake` is called whenever a request arrives, so the
    /// app can schedule a frame to answer it. Refuses a path another live
    /// server already holds; a stale file from a crash is replaced.
    ///
    /// Liveness is an exclusive lock on `<path>.lock`, held for the server's
    /// lifetime and released by the OS when the process exits or crashes.
    /// Probing the socket file with a connect is not reliable: on macOS a
    /// connect to a leftover file can succeed with nobody listening.
    pub fn start(path: &Path, wake: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        Self::start_at(path, 1, Arc::new(wake)).map_err(StartError::into_message)
    }

    /// Listen at the first free numbered address from `base` (`base`, then
    /// `<name>-2.sock`, `-3` … up to [`MAX_SERVERS`]), so a second copy of
    /// the app gets its own bridge instead of none (Jason, 2026-12-04).
    pub fn start_next_free(
        base: &Path,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        for number in 1..=MAX_SERVERS {
            match Self::start_at(&numbered_socket_path(base, number), number, wake.clone()) {
                Ok(server) => return Ok(server),
                Err(StartError::Busy(_)) => continue,
                Err(StartError::Other(e)) => return Err(e),
            }
        }
        Err(format!(
            "{MAX_SERVERS} copies of Operandi are already serving MCP next to {}",
            base.display()
        ))
    }

    fn start_at(
        path: &Path,
        number: u32,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, StartError> {
        let other = |e: String| StartError::Other(e);
        let lock_path = lock_path(path);
        let mut lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(|e| other(format!("{}: {e}", lock_path.display())))?;
        // A child process forked while the previous holder closed the file
        // keeps a copy of the lock until it execs, so allow a short wait.
        let mut attempts = 0;
        let locked = loop {
            match lock.try_lock() {
                Err(std::fs::TryLockError::WouldBlock) if attempts < 20 => {
                    attempts += 1;
                    std::thread::sleep(Duration::from_millis(10));
                }
                other => break other,
            }
        };
        match locked {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(StartError::Busy(format!(
                    "another Operandi is already serving MCP at {}",
                    path.display()
                )));
            }
            Err(std::fs::TryLockError::Error(e)) => {
                return Err(other(format!("{}: {e}", lock_path.display())));
            }
        }
        // Which process holds it, for `operandi-mcp --list`; best effort.
        let _ = if cfg!(windows) {
            std::fs::write(pid_path(path), std::process::id().to_string())
        } else {
            lock.set_len(0)
                .and_then(|()| write!(lock, "{}", std::process::id()))
        };
        // We hold the lock, so any socket file here is a leftover.
        if std::fs::symlink_metadata(path).is_ok() {
            std::fs::remove_file(path).map_err(|e| other(format!("{}: {e}", path.display())))?;
        }
        let listener =
            UnixListener::bind(path).map_err(|e| other(format!("{}: {e}", path.display())))?;
        crate::socket_access::restrict_to_owner(path)
            .map_err(|e| other(format!("{}: {e}", path.display())))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| other(format!("{}: {e}", path.display())))?;
        let (send, requests) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let connections = Arc::new(Mutex::new(Vec::new()));
        {
            let stop = stop.clone();
            let connections = connections.clone();
            std::thread::Builder::new()
                .name("operandi-mcp-listen".into())
                .spawn(move || accept_loop(listener, send, stop, connections, wake))
                .map_err(|e| other(e.to_string()))?;
        }
        Ok(Self {
            _lock: lock,
            path: path.to_owned(),
            number,
            requests,
            stop,
            connections,
        })
    }

    /// Which numbered address this is: 1 for the default, 2 for `-2` …
    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Requests that arrived since the last call, oldest first.
    pub fn take_requests(&self) -> Vec<Request> {
        self.requests.try_iter().collect()
    }

    /// Clients connected right now.
    pub fn client_count(&self) -> usize {
        self.connections.lock().map(|c| c.len()).unwrap_or(0)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(connections) = self.connections.lock() {
            for (_, c) in connections.iter() {
                let _ = c.shutdown(std::net::Shutdown::Both);
            }
        }
        let _ = std::fs::remove_file(&self.path);
        if cfg!(windows) {
            let _ = std::fs::remove_file(pid_path(&self.path));
        }
    }
}

fn accept_loop(
    listener: UnixListener,
    send: Sender<Request>,
    stop: Arc<AtomicBool>,
    connections: Connections,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut next = 0u64;
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let Ok(handle) = stream.try_clone() else {
                    continue;
                };
                next += 1;
                let id = next;
                if let Ok(mut list) = connections.lock() {
                    list.push((id, handle));
                }
                let send = send.clone();
                let wake = wake.clone();
                let connections = connections.clone();
                let _ = std::thread::Builder::new()
                    .name("operandi-mcp-client".into())
                    .spawn(move || {
                        serve_client(stream, send, wake);
                        if let Ok(mut list) = connections.lock() {
                            list.retain(|(i, _)| *i != id);
                        }
                    });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn serve_client(stream: UnixStream, send: Sender<Request>, wake: Arc<dyn Fn() + Send + Sync>) {
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let (reply, answer) = mpsc::channel();
        if send.send(Request { line, reply }).is_err() {
            break;
        }
        wake();
        // The app answers between frames; the channel closes only when the
        // bridge is switched off or the app quits.
        let Ok(response) = answer.recv() else { break };
        if let Some(response) = response
            && (writeln!(out, "{response}").is_err() || out.flush().is_err())
        {
            break;
        }
    }
}

/// `operandi-mcp --attach`: forward stdin lines to the app's socket and its
/// answers to stdout, until either side closes.
pub fn attach(path: &Path) -> Result<(), String> {
    let stream = UnixStream::connect(path).map_err(|e| {
        format!(
            "can't reach a running Operandi at {} ({e}). Is the app open with Window > MCP Bridge on?",
            path.display()
        )
    })?;
    let mut to_app = stream.try_clone().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if writeln!(to_app, "{line}").is_err() || to_app.flush().is_err() {
                break;
            }
        }
        let _ = to_app.shutdown(std::net::Shutdown::Write);
    });
    let mut out = std::io::stdout().lock();
    for line in BufReader::new(stream).lines() {
        let line = line.map_err(|e| e.to_string())?;
        writeln!(out, "{line}").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default address in a folder named `tmp`.
    fn base() -> PathBuf {
        Path::new("tmp").join("operandi-mcp.sock")
    }

    #[test]
    fn copies_number_their_address_from_the_base() {
        let tmp = Path::new("tmp");
        assert_eq!(numbered_socket_path(&base(), 0), base());
        assert_eq!(numbered_socket_path(&base(), 1), base());
        assert_eq!(
            numbered_socket_path(&base(), 2),
            tmp.join("operandi-mcp-2.sock")
        );
        assert_eq!(
            numbered_socket_path(&base(), MAX_SERVERS),
            tmp.join("operandi-mcp-16.sock")
        );
        // No extension, and only the last of several dots moves.
        assert_eq!(
            numbered_socket_path(&tmp.join("bridge"), 3),
            tmp.join("bridge-3")
        );
        assert_eq!(
            numbered_socket_path(&tmp.join("my.app.sock"), 2),
            tmp.join("my.app-2.sock")
        );
        assert_eq!(numbered_socket_path(&base(), 2).parent(), Some(tmp));
    }

    #[test]
    fn the_lock_and_pid_files_sit_beside_their_socket() {
        let tmp = Path::new("tmp");
        assert_eq!(lock_path(&base()), tmp.join("operandi-mcp.sock.lock"));
        // Windows can't read a locked file, so the pid has its own there.
        let pid = if cfg!(windows) {
            tmp.join("operandi-mcp.sock.pid")
        } else {
            lock_path(&base())
        };
        assert_eq!(pid_path(&base()), pid);
        let second = numbered_socket_path(&base(), 2);
        for file in [lock_path(&second), pid_path(&second)] {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.starts_with("operandi-mcp-2.sock"), "{name}");
        }
    }
}
