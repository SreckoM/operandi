//! The in-app transport: a socket server whose requests a host answers on its
//! own thread, and `operandi-mcp --attach` forwarding stdio to it.
#![cfg(any(unix, windows))]
use operandi_mcp::server::{Server, UnixListener, UnixStream};
use operandi_mcp::{Bridge, protocol};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The longest any one answer, hang-up or exit may take before the test
/// fails instead of hanging; generous for a busy CI machine. The first
/// answer through `--attach` includes launching the bridge binary, which
/// on the maintainer's Mac (Cycles linked in, first-launch security scan
/// of a fresh build) took over 10 s in the merge check, 2026-12-16.
const WAIT: Duration = Duration::from_secs(60);
/// How long a quiet connection must stay quiet to count as "no answer".
const QUIET: Duration = Duration::from_millis(300);

/// A folder of its own for one test's socket (and the access list file
/// read back next to it), removed afterwards, so tests running at once
/// never share a path.
struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("op-mcp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TestDir(dir)
    }

    fn socket(&self, name: &str) -> PathBuf {
        self.0.join(format!("op-mcp-{name}.sock"))
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a reader saw next: a line, the end of the stream (a read of 0
/// bytes), or a read error, which is not an end.
#[derive(Debug)]
enum Got {
    Line(String),
    End,
    Failed(String),
}

/// Lines from a stream, read on their own thread so every wait has a
/// limit: a peer that never answers fails the test instead of hanging it.
struct Lines(mpsc::Receiver<Got>);

impl Lines {
    fn new(from: impl Read + Send + 'static) -> Self {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let mut from = BufReader::new(from);
            loop {
                let mut line = String::new();
                let got = match from.read_line(&mut line) {
                    Ok(0) => Got::End,
                    Ok(_) => Got::Line(line),
                    Err(e) => Got::Failed(e.to_string()),
                };
                let last = !matches!(got, Got::Line(_));
                if send.send(got).is_err() || last {
                    break;
                }
            }
        });
        Lines(receive)
    }

    /// The next thing read within `limit`, or `None` if nothing came.
    fn within(&self, limit: Duration) -> Option<Got> {
        self.0.recv_timeout(limit).ok()
    }

    /// Asserts the stream ends (a clean read of 0 bytes) within [`WAIT`].
    fn assert_ends(&self) {
        match self.within(WAIT) {
            Some(Got::End) => {}
            // The old check counted a read error as an end (independent
            // review, 2026-12-16): a broken connection isn't a clean close.
            Some(Got::Failed(e)) => panic!("a read error, not a clean end: {e}"),
            other => panic!("expected the connection to end, got {other:?}"),
        }
    }
}

/// A host thread answering requests like the app does. Stopping it is
/// `finish`; if the test panics first, dropping it still stops and joins
/// the thread, so a failed test leaves no host running.
struct Hosted {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Bridge>>,
}

impl Hosted {
    fn new(server: Server) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut bridge = Bridge::new();
            while !flag.load(Ordering::SeqCst) {
                for r in server.take_requests() {
                    let response = protocol::handle_line(&mut bridge, &r.line);
                    r.respond(response);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(server);
            bridge
        });
        Hosted {
            stop,
            thread: Some(thread),
        }
    }

    /// Stops the host and returns its editor.
    fn finish(mut self) -> Bridge {
        self.stop.store(true, Ordering::SeqCst);
        let thread = self.thread.take().unwrap();
        thread.join().unwrap()
    }
}

impl Drop for Hosted {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A child process that is killed and reaped if the test ends early.
struct Reaped(Child);

impl Reaped {
    /// Waits up to [`WAIT`] for the child to exit; panics if it doesn't.
    fn exits_within_wait(&mut self) -> std::process::ExitStatus {
        let end = Instant::now() + WAIT;
        while Instant::now() < end {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the child didn't exit within {WAIT:?}");
    }
}

impl Drop for Reaped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
fn assert_owner_only(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// The socket file's access list is exactly "this user, full control",
/// protected from the folder's entries. Read back with `icacls /save`,
/// which writes it as SDDL (UTF-16) whatever the system language.
#[cfg(windows)]
fn assert_owner_only(path: &Path) {
    use operandi_mcp::socket_access::{current_user_sid, owner_only_sddl};
    let saved = path.with_extension("acl");
    let status = std::process::Command::new("icacls")
        .arg(path)
        .arg("/save")
        .arg(&saved)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = std::fs::read(&saved).unwrap();
    let _ = std::fs::remove_file(&saved);
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let text = String::from_utf16_lossy(&units);
    let sddl = text.lines().nth(1).unwrap_or_default().trim();
    let sid = current_user_sid().unwrap();
    // icacls adds `AI` (auto-inherit) to the flags; the entries must match.
    let got = sddl.replace("D:PAI", "D:P");
    assert!(
        [owner_only_sddl(&sid), owner_only_sddl(&sddl_alias(&sid))].contains(&got),
        "{text}"
    );
}

/// The short name SDDL writes for a well-known account instead of its SID:
/// `LA` for the machine's built-in Administrator (RID 500), which GitHub's
/// Windows runners run as. Any other account keeps its SID.
#[cfg(windows)]
fn sddl_alias(sid: &str) -> String {
    /// The built-in Administrator account's relative id.
    const BUILTIN_ADMINISTRATOR_RID: &str = "-500";
    if sid.starts_with("S-1-5-21-") && sid.ends_with(BUILTIN_ADMINISTRATOR_RID) {
        "LA".to_owned()
    } else {
        sid.to_owned()
    }
}

/// Sends one request and waits up to `limit` for its answer line.
fn call(
    out: &mut impl Write,
    input: &Lines,
    id: u64,
    method: &str,
    params: Value,
    limit: Duration,
) -> Result<Value, String> {
    let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    writeln!(out, "{msg}").map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    match input.within(limit) {
        Some(Got::Line(line)) => serde_json::from_str(&line).map_err(|e| e.to_string()),
        other => Err(format!("no answer to {method} within {limit:?}: {other:?}")),
    }
}

/// `call` that must be answered within [`WAIT`].
fn rpc(out: &mut impl Write, input: &Lines, id: u64, method: &str, params: Value) -> Value {
    call(out, input, id, method, params, WAIT).unwrap()
}

#[test]
fn socket_clients_drive_the_host_editor() {
    let dir = TestDir::new("drive");
    let path = dir.socket("drive");
    let (woke, wakes) = mpsc::channel();
    let server = Server::start(&path, move || {
        let _ = woke.send(());
    })
    .unwrap();
    // Owner-only, and a second server can't take the path over.
    assert_owner_only(&path);
    assert!(
        Server::start(&path, || {})
            .err()
            .unwrap()
            .contains("already serving")
    );
    let hosted = Hosted::new(server);

    let stream = UnixStream::connect(&path).unwrap();
    let mut out = stream.try_clone().unwrap();
    let input = Lines::new(stream);
    let init = rpc(&mut out, &input, 1, "initialize", json!({}));
    assert_eq!(init["result"]["serverInfo"]["name"], "operandi-mcp");
    assert!(
        wakes.recv_timeout(Duration::from_secs(5)).is_ok(),
        "host was woken"
    );
    // A notification gets no reply, so the next answer is for the next call.
    writeln!(
        out,
        r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
    )
    .unwrap();
    let r = rpc(
        &mut out,
        &input,
        2,
        "tools/call",
        json!({"name": "tool_run", "arguments": {"tool": "prim.cube"}}),
    );
    assert_eq!(r["id"], 2);
    assert_eq!(r["result"]["structuredContent"]["active"]["faces"], 6);

    let bridge = hosted.finish();
    assert_eq!(bridge.editor.scene.active().unwrap().mesh.faces.len(), 6);
    // Switching off ends the connection (a clean end, not a read error)
    // and removes the socket file.
    input.assert_ends();
    assert!(!path.exists());
}

/// A host that is slow to switch off keeps the connection open until it
/// does, then ends it cleanly: the end isn't early, and isn't lost.
#[test]
fn a_host_that_stops_later_ends_the_connection_then() {
    let dir = TestDir::new("late");
    let path = dir.socket("late");
    let hosted = Hosted::new(Server::start(&path, || {}).unwrap());
    let stream = UnixStream::connect(&path).unwrap();
    let mut out = stream.try_clone().unwrap();
    let input = Lines::new(stream);
    rpc(&mut out, &input, 1, "initialize", json!({}));
    assert!(
        input.within(QUIET).is_none(),
        "the connection stays open while the host runs"
    );
    std::thread::sleep(QUIET);
    hosted.finish();
    input.assert_ends();
    assert!(!path.exists());
}

/// A server whose host never answers (a frozen app) fails the call
/// within the limit instead of hanging, and still ends the connection
/// when it switches off.
#[test]
fn a_silent_host_fails_within_the_limit() {
    let dir = TestDir::new("silent");
    let path = dir.socket("silent");
    let server = Server::start(&path, || {}).unwrap();
    let stream = UnixStream::connect(&path).unwrap();
    let mut out = stream.try_clone().unwrap();
    let input = Lines::new(stream);
    let started = Instant::now();
    let r = call(&mut out, &input, 1, "initialize", json!({}), QUIET);
    assert!(r.is_err(), "nobody answered, yet: {r:?}");
    assert!(
        started.elapsed() < WAIT,
        "the failure took {:?}",
        started.elapsed()
    );
    drop(server);
    input.assert_ends();
}

#[test]
fn a_stale_socket_file_is_replaced() {
    let dir = TestDir::new("stale");
    let path = dir.socket("stale");
    // A crash leaves the socket file behind with nobody listening.
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    let server = Server::start(&path, || {}).unwrap();
    assert!(UnixStream::connect(&path).is_ok());
    drop(server);
    assert!(!path.exists());
    // Switching off releases the path for the next start.
    let again = Server::start(&path, || {}).unwrap();
    drop(again);
}

#[test]
fn attach_forwards_stdio_to_the_running_host() {
    let dir = TestDir::new("attach");
    let path = dir.socket("attach");
    let hosted = Hosted::new(Server::start(&path, || {}).unwrap());

    let mut child = Reaped(
        Command::new(env!("CARGO_BIN_EXE_operandi-mcp"))
            .arg("--attach")
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut stdin = child.0.stdin.take().unwrap();
    let stdout = Lines::new(child.0.stdout.take().unwrap());
    let r = rpc(
        &mut stdin,
        &stdout,
        1,
        "tools/call",
        json!({"name": "tool_run", "arguments": {"tool": "prim.sphere"}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let info = rpc(
        &mut stdin,
        &stdout,
        2,
        "tools/call",
        json!({"name": "scene_info", "arguments": {}}),
    );
    assert_eq!(info["id"], 2);
    drop(stdin); // client hangs up
    assert!(child.exits_within_wait().success());
    stdout.assert_ends();

    let bridge = hosted.finish();
    assert!(!bridge.editor.scene.active().unwrap().mesh.faces.is_empty());
}

#[test]
fn attach_without_a_running_app_explains() {
    let out = Command::new(env!("CARGO_BIN_EXE_operandi-mcp"))
        .args(["--attach", "/nonexistent/operandi.sock"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("MCP Bridge"));
}

/// A second copy of the app gets the next free address instead of no
/// bridge, `running` lists both, and a freed address is reused first
/// (Jason, 2026-12-04).
#[test]
fn a_second_server_takes_the_next_free_address() {
    use operandi_mcp::server::{numbered_socket_path, running};
    let dir = TestDir::new("next");
    let base = dir.socket("next");
    let first = Server::start_next_free(&base, || {}).unwrap();
    let second = Server::start_next_free(&base, || {}).unwrap();
    assert_eq!((first.number(), first.path()), (1, base.as_path()));
    assert_eq!(second.number(), 2);
    assert_eq!(second.path(), numbered_socket_path(&base, 2));
    assert!(second.path().to_string_lossy().ends_with("-next-2.sock"));
    let listed = running(&base);
    assert_eq!(
        listed.iter().map(|r| r.number).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(listed[1].pid, Some(std::process::id()));
    assert!(UnixStream::connect(second.path()).is_ok());

    drop(first);
    assert_eq!(running(&base).len(), 1, "a stopped server isn't listed");
    let third = Server::start_next_free(&base, || {}).unwrap();
    assert_eq!(third.number(), 1, "the freed default address is reused");
}
