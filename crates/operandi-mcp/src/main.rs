//! `operandi-mcp`: a headless Operandi session served over MCP stdio.
//!
//! `operandi-mcp`                 serve MCP on stdin/stdout (headless scene)
//! `operandi-mcp --attach [SOCK]` forward MCP on stdin/stdout to the running
//!                                app (Window > MCP Bridge), so the agent
//!                                drives the scene on screen. SOCK is a
//!                                socket path, or a number for the Nth copy
//!                                of the app (`--attach 2`); without it, the
//!                                lowest-numbered running copy
//! `operandi-mcp --list`          list the running copies' addresses
//! `operandi-mcp --recipe FILE`   run a JSON recipe (array of
//!                                `{"tool": name, "arguments": {...}}`) and
//!                                print one result line per step
use operandi_mcp::{Bridge, protocol};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.as_slice() {
        [] => serve(),
        [flag, path] if flag == "--recipe" => recipe(path),
        [flag] if flag == "--attach" => attach(None),
        [flag, path] if flag == "--attach" => attach(Some(path)),
        [flag] if flag == "--list" => list(),
        _ => {
            eprintln!("usage: operandi-mcp [--recipe FILE | --attach [SOCKET | N] | --list]");
            2
        }
    };
    std::process::exit(code);
}

#[cfg(any(unix, windows))]
fn attach(choice: Option<&String>) -> i32 {
    let path = match attach_path(choice) {
        Ok(path) => path,
        Err(e) => {
            eprintln!("operandi-mcp: {e}");
            return 1;
        }
    };
    match operandi_mcp::server::attach(&path) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("operandi-mcp: {e}");
            1
        }
    }
}

/// Where `--attach` connects: a path as given; a number as that copy's
/// address; nothing as `OPERANDI_MCP_SOCKET`, else the lowest-numbered
/// copy running (saying so when there are several), else the default.
#[cfg(any(unix, windows))]
fn attach_path(choice: Option<&String>) -> Result<std::path::PathBuf, String> {
    use operandi_mcp::server::{default_base, numbered_socket_path, running, socket_override};
    if let Some(choice) = choice {
        return Ok(match choice.parse::<u32>() {
            Ok(number) if number >= 1 => numbered_socket_path(&default_base(), number),
            Ok(_) => return Err("copy numbers start at 1".into()),
            Err(_) => std::path::PathBuf::from(choice),
        });
    }
    if let Some(path) = socket_override() {
        return Ok(path);
    }
    let copies = running(&default_base());
    if copies.len() > 1 {
        let others: Vec<String> = copies[1..].iter().map(|c| c.number.to_string()).collect();
        eprintln!(
            "operandi-mcp: {} copies of Operandi are serving; attaching to copy {} \
             (--attach {} for another, --list to see them)",
            copies.len(),
            copies[0].number,
            others.join(" or ")
        );
    }
    Ok(copies
        .first()
        .map(|c| c.path.clone())
        .unwrap_or_else(default_base))
}
#[cfg(not(any(unix, windows)))]
fn attach(_: Option<&String>) -> i32 {
    eprintln!("operandi-mcp: --attach needs macOS, Linux or Windows 10 (1803) or later");
    2
}

/// `--list`: one line per running copy (number, address, process id).
#[cfg(any(unix, windows))]
fn list() -> i32 {
    let copies = operandi_mcp::server::running(&operandi_mcp::server::default_base());
    if copies.is_empty() {
        println!("No Operandi is serving MCP (Window > MCP Bridge).");
    }
    for copy in copies {
        let pid = copy.pid.map(|p| format!("  pid {p}")).unwrap_or_default();
        println!("{}  {}{pid}", copy.number, copy.path.display());
    }
    0
}
#[cfg(not(any(unix, windows)))]
fn list() -> i32 {
    eprintln!("operandi-mcp: --list needs macOS, Linux or Windows 10 (1803) or later");
    2
}

fn serve() -> i32 {
    let mut bridge = Bridge::new();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { return 1 };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = protocol::handle_line(&mut bridge, &line)
            && (writeln!(out, "{response}").is_err() || out.flush().is_err())
        {
            return 1;
        }
    }
    0
}

fn recipe(path: &str) -> i32 {
    let steps: Vec<Value> = match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
    {
        Ok(steps) => steps,
        Err(e) => {
            eprintln!("{path}: {e}");
            return 2;
        }
    };
    let mut bridge = Bridge::new();
    let mut failed = false;
    for (i, step) in steps.iter().enumerate() {
        let name = step["tool"].as_str().unwrap_or_default();
        let line = match bridge.call(name, &step["arguments"]) {
            Ok(result) => json!({"step": i, "tool": name, "ok": true, "result": result}),
            Err(error) => {
                failed = true;
                json!({"step": i, "tool": name, "ok": false, "error": error})
            }
        };
        println!("{line}");
        if failed {
            break;
        }
    }
    i32::from(failed)
}
