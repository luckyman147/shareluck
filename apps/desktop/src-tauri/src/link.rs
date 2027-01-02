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
#[cfg_attr(not(windows), allow(dead_code))]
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
    Err(NOT_RUNNING.into())
}

#[cfg(windows)]
pub use windows_pipe::{serve, stop_helpers};

#[cfg(windows)]
mod windows_pipe {
    use super::*;
    use std::fs::File;
    use std::hash::{Hash, Hasher};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::time::{Duration, Instant};
    use windows::core::{w, HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, LocalFree, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT,
    };
    use windows::Win32::Security::{GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        PIPE_WAIT,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, GetCurrentProcess, OpenProcessToken, SetEvent, WaitForSingleObject, INFINITE,
    };

    /// One name per Windows user, and another one for test data.
    fn name() -> String {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (std::env::var_os("USERDOMAIN"), std::env::var_os("USERNAME"), std::env::var_os(crate::TEST_DATA)).hash(&mut hash);
        format!(r"\\.\pipe\team-day-{:016x}", hash.finish())
    }

    /// A Windows user as text, such as "S-1-5-21-…".
    unsafe fn name_of(user: PSID) -> Option<String> {
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user, &mut text).ok()?;
        let name = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0 as _)));
        name
    }

    fn own_user() -> Option<String> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            // Aligned for the structure that Windows writes into it.
            let mut space = [0u64; 32];
            let mut used = 0;
            let read = GetTokenInformation(token, TokenUser, Some(space.as_mut_ptr() as _), size_of_val(&space) as u32, &mut used);
            let _ = CloseHandle(token);
            read.ok()?;
            name_of((*(space.as_ptr() as *const TOKEN_USER)).User.Sid)
        }
    }

    fn owner_of(pipe: &File) -> Option<String> {
        unsafe {
            let (mut owner, mut descriptor) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
            let pipe = HANDLE(pipe.as_raw_handle() as _);
            GetSecurityInfo(pipe, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, Some(&mut descriptor)).ok().ok()?;
            let name = name_of(owner);
            LocalFree(Some(HLOCAL(descriptor.0)));
            name
        }
    }

    /// Another person on this computer could have taken the name first, to read the tasks or to put
    /// words into the AI tool. They cannot make a pipe that belongs to someone else, so its owner tells.
    fn is_ours(pipe: &File) -> bool {
        let owner = owner_of(pipe);
        owner.is_some() && owner == own_user()
    }

    pub fn open() -> Option<File> {
        // The app makes the next free place right after each connection, so one short wait is enough.
        let busy_until = Instant::now() + Duration::from_secs(5);
        let mut missing = 0;
        while missing < 10 && Instant::now() < busy_until {
            match std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION.0).open(name()) {
                Ok(pipe) => return is_ours(&pipe).then_some(pipe),
                Err(e) => {
                    // Busy means that the app is there and answers someone else.
                    missing += i32::from(e.kind() == std::io::ErrorKind::NotFound);
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
        None
    }

    /// One place for one helper. Only this Windows user may use it, and nobody over the network. With
    /// `first`, it fails when any program already uses the name.
    fn place(first: bool) -> Option<File> {
        let me = own_user()?;
        let rules = HSTRING::from(format!("O:{me}D:P(A;;GA;;;{me})"));
        let kind = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let how = if first { PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE } else { PIPE_ACCESS_DUPLEX };
        unsafe {
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&rules, SDDL_REVISION_1, &mut descriptor, None).ok()?;
            let only_me = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor.0, bInheritHandle: false.into() };
            let place = CreateNamedPipeW(&HSTRING::from(name()), how, kind, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, Some(&only_me));
            LocalFree(Some(HLOCAL(descriptor.0)));
            // Closes the pipe when it goes out of use.
            (!place.is_invalid()).then(|| File::from_raw_handle(place.0 as _))
        }
    }

    /// Answers the helpers while the app runs.
    pub fn serve(handle: impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static) {
        let handle = std::sync::Arc::new(handle);
        std::thread::spawn(move || {
            // The next place exists before the last one closes, so the name stays ours.
            let mut next = None;
            loop {
                let Some(mut pipe) = next.take().or_else(|| place(true)) else {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                };
                let came = unsafe { ConnectNamedPipe(HANDLE(pipe.as_raw_handle() as _), None).is_ok() || GetLastError() == ERROR_PIPE_CONNECTED };
                next = place(false);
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
                    let _ = unsafe { FlushFileBuffers(HANDLE(pipe.as_raw_handle() as _)) };
                });
            }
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
        // A name that is taken already is noticed.
        let taken = place(true).unwrap();
        assert!(place(true).is_none());
        assert!(own_user().unwrap().starts_with("S-1-") && is_ours(&taken));
        // A pipe of Windows itself belongs to another user.
        let open_system = || std::fs::OpenOptions::new().read(true).write(true).open(r"\\.\pipe\lsass");
        let system = (0..100).find_map(|_| open_system().map_err(|_| std::thread::sleep(Duration::from_millis(20))).ok()).unwrap();
        assert!(owner_of(&system).is_some() && !is_ours(&system));
        drop(taken);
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
