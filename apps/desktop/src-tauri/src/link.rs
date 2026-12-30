//! The connection for AI tools. The tool starts `team-day --mcp` and speaks the Model Context
//! Protocol with it: one JSON message per line. That small process holds no data. It passes each
//! request to the running app over a named pipe, so only the app itself opens the database.
//!
//!   Claude Code / OpenCode  <- stdin, stdout ->  team-day --mcp  <- named pipe ->  the app

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};

pub const MCP: &str = "--mcp";
/// Newest first. The tool's own version is used when it is one of these.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const MAX_MESSAGE: u64 = 256 * 1024;
const NOT_RUNNING: &str = "Team Day is not running. Ask the user to start it, then try again.";

fn tools() -> Value {
    json!([
        {
            "name": "list_tasks",
            "title": "Read tasks",
            "description": "Reads the user's tasks in Team Day, their day planner. Without dates it returns the last 7 days, today and the next 7 days. Each task has a title, a day, a status (todo, doing or done) and sometimes a note, a due time and a length in minutes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "from": { "type": "string", "description": "First day, YYYY-MM-DD" },
                    "to": { "type": "string", "description": "Last day, YYYY-MM-DD, at most 62 days later" }
                },
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "suggest_tasks",
            "title": "Suggest tasks for today",
            "description": "Suggests tasks for the user's day in Team Day. They are shown as suggestions; only the user can add them to the list. Read the tasks first, do not repeat them, and suggest few and concrete tasks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "suggestions": {
                        "type": "array", "minItems": 1, "maxItems": 8,
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": { "type": "string", "maxLength": 200, "description": "Short, starting with a verb, in the user's language" },
                                "why": { "type": "string", "maxLength": 200, "description": "One short sentence for the user" },
                                "minutes": { "type": "integer", "minimum": 1, "maximum": 600 }
                            },
                            "required": ["title"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["suggestions"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false }
        }
    ])
}

/// Answers one message. `ask` passes a request to the app. Notifications get no answer.
fn answer(message: &Value, client: &mut String, ask: &dyn Fn(&Value) -> Result<Value, String>) -> Option<Value> {
    let id = message.get("id").filter(|id| !id.is_null())?;
    let params = &message["params"];
    let result = match message["method"].as_str()? {
        "initialize" => {
            *client = params["clientInfo"]["name"].as_str().unwrap_or_default().to_owned();
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            json!({
                "protocolVersion": VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "team-day", "title": "Team Day", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Team Day is the user's day planner. Use it when the user asks about their tasks or wants help planning the day. You can read tasks and suggest new ones, but not add, change or delete them."
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            if !["list_tasks", "suggest_tasks"].contains(&name) {
                return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32602, "message": "Unknown tool" } }));
            }
            let (text, failed) = match ask(&json!({ "tool": name, "with": params["arguments"], "client": client.as_str() })) {
                Ok(found) => (found.to_string(), false),
                Err(problem) => (problem, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "Method not found" } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Runs as the AI tool's helper until the tool closes the connection.
pub fn run_mcp() {
    #[cfg(windows)]
    windows_pipe::leave_when_asked();
    let mut client = String::new();
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => answer(&message, &mut client, &ask_app),
            Err(_) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Not JSON" } })),
        };
        if let Some(reply) = reply {
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

/// One request on one connection: a line there, a line back.
fn exchange(mut pipe: impl Read + Write, request: &Value) -> Option<Value> {
    writeln!(pipe, "{request}").ok()?;
    let mut line = String::new();
    BufReader::new(pipe.take(MAX_MESSAGE)).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

#[cfg(windows)]
fn ask_app(request: &Value) -> Result<Value, String> {
    let reply = windows_pipe::open().and_then(|pipe| exchange(pipe, request)).ok_or(NOT_RUNNING)?;
    match reply["problem"].as_str() {
        Some(problem) => Err(problem.to_owned()),
        None => Ok(reply["found"].clone()),
    }
}

#[cfg(not(windows))]
fn ask_app(_: &Value) -> Result<Value, String> {
    let _ = exchange::<std::fs::File>;
    Err(NOT_RUNNING.into())
}

#[cfg(windows)]
pub use windows_pipe::{serve, stop_helpers};

#[cfg(windows)]
mod windows_pipe {
    use super::*;
    use std::fs::File;
    use std::hash::{Hash, Hasher};
    use std::os::windows::io::FromRawHandle;
    use std::time::Duration;
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::{GetLastError, ERROR_PIPE_CONNECTED};
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        PIPE_WAIT,
    };
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};

    /// One name per Windows user, and another one for test data.
    fn name() -> String {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (std::env::var_os("USERDOMAIN"), std::env::var_os("USERNAME"), std::env::var_os(crate::TEST_DATA)).hash(&mut hash);
        format!(r"\\.\pipe\team-day-{:016x}", hash.finish())
    }

    pub fn open() -> Option<File> {
        // The app makes the next free place right after each connection, so one short wait is enough.
        for _ in 0..10 {
            match std::fs::OpenOptions::new().read(true).write(true).open(name()) {
                Ok(pipe) => return Some(pipe),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(20)),
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        None
    }

    /// Answers the helpers while the app runs. Windows lets only this user and administrators send
    /// something here, and nobody over the network.
    pub fn serve(handle: impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static) {
        let handle = std::sync::Arc::new(handle);
        std::thread::spawn(move || loop {
            let kind = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
            let place = unsafe {
                CreateNamedPipeW(&HSTRING::from(name()), PIPE_ACCESS_DUPLEX, kind, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, None)
            };
            if place.is_invalid() {
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
            // Closes the pipe when it goes out of use.
            let mut pipe = unsafe { File::from_raw_handle(place.0 as _) };
            let came = unsafe { ConnectNamedPipe(place, None).is_ok() || GetLastError() == ERROR_PIPE_CONNECTED };
            if !came {
                continue;
            }
            let handle = handle.clone();
            std::thread::spawn(move || {
                let mut line = String::new();
                if BufReader::new((&pipe).take(MAX_MESSAGE)).read_line(&mut line).is_err() {
                    return;
                }
                let reply = match serde_json::from_str(&line).map_err(|_| "Not understood".to_owned()).and_then(|r| handle(&r)) {
                    Ok(found) => json!({ "found": found }),
                    Err(problem) => json!({ "problem": problem }),
                };
                let _ = writeln!(pipe, "{reply}");
                // Waits until the helper has read the answer.
                let _ = unsafe { FlushFileBuffers(windows::Win32::Foundation::HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&pipe) as _)) };
            });
        });
    }

    /// Helpers would keep the program file in use, so the installer could not replace it.
    pub fn stop_helpers() {
        unsafe {
            if let Ok(event) = CreateEventW(None, true, false, w!("Local\\TeamDayHelpersStop")) {
                let _ = SetEvent(event);
                std::thread::sleep(Duration::from_millis(400));
            }
        }
    }

    pub fn leave_when_asked() {
        std::thread::spawn(|| unsafe {
            if let Ok(event) = CreateEventW(None, true, false, w!("Local\\TeamDayHelpersStop")) {
                WaitForSingleObject(event, INFINITE);
                std::process::exit(0);
            }
        });
    }

    #[cfg(test)]
    #[test]
    fn requests_reach_the_app_and_come_back() {
        std::env::set_var(crate::TEST_DATA, format!("pipe-test-{}", std::process::id()));
        assert_eq!(ask_app(&json!({})).unwrap_err(), NOT_RUNNING);
        serve(|r| if r["n"] == 13 { Err("no".into()) } else { Ok(json!({ "back": r["n"], "long": "é".repeat(50_000) })) });
        let all: Vec<_> = (0..20).map(|n| std::thread::spawn(move || (n, ask_app(&json!({ "n": n }))))).collect();
        for one in all {
            let (n, reply) = one.join().unwrap();
            match reply {
                Ok(found) => assert_eq!(found["back"], n),
                Err(problem) => assert_eq!((n, problem.as_str()), (13, "no")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
    }

    #[test]
    fn follows_the_protocol() {
        let mut client = String::new();
        let nobody = |_: &Value| Err(NOT_RUNNING.to_owned());
        let hello = say("initialize", json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude-code" } }));
        let reply = answer(&hello, &mut client, &nobody).unwrap();
        assert_eq!((reply["id"].as_i64(), reply["result"]["protocolVersion"].as_str()), (Some(7), Some("2025-06-18")));
        assert_eq!(client, "claude-code");
        let future = say("initialize", json!({ "protocolVersion": "2099-01-01" }));
        assert_eq!(answer(&future, &mut client.clone(), &nobody).unwrap()["result"]["protocolVersion"], VERSIONS[0]);
        assert_eq!(answer(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &mut client, &nobody), None);
        assert_eq!(answer(&say("tools/list", json!({})), &mut client, &nobody).unwrap()["result"]["tools"].as_array().unwrap().len(), 2);
        assert_eq!(answer(&say("resources/list", json!({})), &mut client, &nobody).unwrap()["error"]["code"], -32601);
        assert_eq!(answer(&say("tools/call", json!({ "name": "delete_task" })), &mut client, &nobody).unwrap()["error"]["code"], -32602);

        let call = say("tools/call", json!({ "name": "list_tasks", "arguments": { "from": "2026-12-29" } }));
        let failed = answer(&call, &mut client, &nobody).unwrap();
        assert_eq!((failed["result"]["isError"].as_bool(), failed["result"]["content"][0]["text"].as_str()), (Some(true), Some(NOT_RUNNING)));
        let app = |r: &Value| Ok(r.clone());
        let text = answer(&call, &mut client, &app).unwrap()["result"]["content"][0]["text"].as_str().unwrap().to_owned();
        let request: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(request, json!({ "tool": "list_tasks", "with": { "from": "2026-12-29" }, "client": "claude-code" }));
    }
}
