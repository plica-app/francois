//! Handing a client secret to Claude Code (FR-49): only it can store one, and it does so when it adds
//! a server. The secret goes through the environment, the entry through stdin.
//!
//! No quote of what the CLI prints: its sentence may hold a value.

use super::context::{ContextSpec, Hub};
use super::launch::Launch;
use super::write::{read, Locked};
use super::{files, mask, McpErrorDetail, McpScope};
use crate::ipc::AppError;
use crate::process_util::CommandBuilder;
use serde_json::{Map, Value};
use std::io::{ErrorKind, Read, Write};
use std::process::Stdio;
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(30);
const VARIABLE: &str = "MCP_CLIENT_SECRET";

// ---------- one `claude mcp …` ----------

#[derive(Debug, PartialEq)]
pub enum Ran {
    /// What it printed, at most 64 KiB.
    Done(String),
    Failed,
    /// No `claude` to run.
    Missing,
}

/// Runs to its end, or ends the whole tree at the deadline.
pub fn run(command: CommandBuilder, stdin: Option<String>) -> Ran {
    let command = command.stdout(Stdio::piped());
    let command = match stdin {
        Some(_) => command.stdin(Stdio::piped()),
        None => command,
    };
    let child = match command.start_owned() {
        Ok(child) => child,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ran::Missing,
        Err(_) => return Ran::Failed,
    };
    if let Some((mut pipe, text)) = child.take_stdin().zip(stdin) {
        std::thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    let output = child.take_stdout().map(|stdout| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let mut stdout = stdout.take(64 * 1024);
            let _ = stdout.read_to_end(&mut text);
            let _ = std::io::copy(&mut stdout.into_inner(), &mut std::io::sink());
            String::from_utf8_lossy(&text).into_owned()
        })
    });
    let started = Instant::now();
    while matches!(child.try_wait(), Ok(None)) && started.elapsed() < DEADLINE {
        std::thread::sleep(Duration::from_millis(20));
    }
    let ended = matches!(child.try_wait(), Ok(Some(_)));
    let status = if ended {
        child.wait()
    } else {
        child.terminate()
    };
    let text = output.and_then(|o| o.join().ok()).unwrap_or_default();
    match status {
        Ok(status) if ended && status.success() => Ran::Done(text),
        // What a shell answers for a command it cannot find (the WSL launch).
        Ok(status) if ended && status.code() == Some(127) => Ran::Missing,
        _ => Ran::Failed,
    }
}

pub fn scope_word(scope: McpScope) -> &'static str {
    match scope {
        McpScope::Local => "local",
        McpScope::Project => "project",
        McpScope::User => "user",
    }
}

/// Every `claude mcp` loads the account's file, whatever the scope, and replaces it when it cannot read
/// it. To be asked before any of them runs.
pub fn account_file_reads(spec: &ContextSpec) -> Result<(), AppError> {
    files::claude_json(spec).map_or(Ok(()), |path| read(&path).map(|_| ()))
}

/// `claude mcp remove`: the entry, the token and the client secret.
pub fn remove(hub: &Hub, spec: &ContextSpec, scope: McpScope, name: &str) -> Ran {
    let mut args = vec!["remove", "-s", scope_word(scope)];
    args.extend(operand(name));
    run(hub.command(spec, &Launch::Mcp(&args)), None)
}

/// A repository names its servers as it likes: `--help` must not be read as an option.
fn operand(name: &str) -> Vec<&str> {
    if name.starts_with('-') {
        vec!["--", name]
    } else {
        vec![name]
    }
}

// ---------- the client secret ----------

fn failed(message: &str) -> AppError {
    let mut error = McpErrorDetail::CliFailed.into_error();
    error.message = message.into();
    error
}

/// Only what Claude Code needs to know the server by. The rest is written back afterwards.
fn essentials(entry: &Value) -> Value {
    let keys = ["type", "url", "headers", "oauth"];
    let kept: Map<String, Value> = keys
        .iter()
        .filter_map(|key| Some((key.to_string(), entry.get(key)?.clone())))
        .collect();
    let mut kept = Value::Object(kept);
    if kept.get("type").is_none() {
        kept["type"] = "http".into();
    }
    kept
}

fn may_be_an_argument(entry: &Value) -> bool {
    let headers = entry.get("headers").and_then(Value::as_object);
    headers.is_none_or(Map::is_empty)
        && !mask::launch_of(entry).is_some_and(|l| l.contains(mask::MASK))
}

/// Puts `entry` in the file with its secret stored. Whatever fails, `original` is back in the file.
pub fn store(
    hub: &Hub,
    spec: &ContextSpec,
    file: &Locked,
    name: &str,
    original: Option<Value>,
    entry: &Value,
    secret: &str,
) -> Result<(), AppError> {
    let scope = file.place.scope;
    let folder = file.place.folder_spec(spec);
    account_file_reads(spec)?;
    if file.get(name)?.is_some() != original.is_some() {
        return Err(McpErrorDetail::CliFailed.into_error());
    }

    // Asked before anything is removed.
    let help = Launch::Mcp(&["add-json", "--help"]);
    let reads_stdin = match run(hub.command(&folder, &help), None) {
        Ran::Done(help) => help.contains("stdin"),
        Ran::Missing => return Err(failed("Claude Code is not installed.")),
        Ran::Failed => return Err(McpErrorDetail::CliFailed.into_error()),
    };
    let json = essentials(entry);
    if !reads_stdin && !may_be_an_argument(&json) {
        return Err(failed("Update Claude Code to save a client secret."));
    }
    let json = json.to_string();

    let handed = || {
        if original.is_some() && !matches!(remove(hub, &folder, scope, name), Ran::Done(_)) {
            return Err(McpErrorDetail::CliFailed.into_error());
        }
        let mut args = vec!["add-json", "-s", scope_word(scope), "--client-secret"];
        let mut last = operand(name);
        last.push(if reads_stdin { "-" } else { &json });
        args.extend(last);
        let forwarded = crate::session::account_env(
            folder.config_dir.as_deref(),
            &folder.runtime,
            &["MCP_CLIENT_SECRET/u"],
        );
        let command = hub
            .command(&folder, &Launch::Mcp(&args))
            .envs(forwarded)
            .env(VARIABLE, secret);
        match run(command, reads_stdin.then(|| json.clone())) {
            // Success, and yet nothing there: the secret went somewhere else.
            Ran::Done(_) if file.get(name)?.is_some() => file.set(name, Some(entry.clone())),
            _ => Err(McpErrorDetail::CliFailed.into_error()),
        }
    };
    handed().inspect_err(|_| {
        if let Err(e) = file.set(name, original.clone()) {
            eprintln!("mcp: an entry could not be written back: {:?}", e.code);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::World;
    use crate::mcp::write::Place;
    use serde_json::json;

    fn store_in(
        w: &World,
        scope: McpScope,
        original: Option<Value>,
        entry: &Value,
    ) -> Result<(), AppError> {
        let hub = w.hub();
        let place = Place::new(&w.spec(), scope).unwrap();
        let file = place.lock();
        store(
            &hub,
            &w.spec(),
            &file,
            "crm",
            original,
            entry,
            "canary-secret",
        )
    }

    fn log(w: &World) -> String {
        std::fs::read_to_string(w.path("fake.log")).unwrap_or_default()
    }

    #[test]
    fn the_secret_crosses_the_environment_and_the_entry_stdin() {
        for scope in [McpScope::Local, McpScope::User, McpScope::Project] {
            let w = World::new();
            w.fake(json!({}));
            let old = json!({ "type": "http", "url": "https://h.io", "timeout": 5, "headers": { "X": "canary-header" } });
            let place = Place::new(&w.spec(), scope).unwrap();
            place.lock().set("crm", Some(old.clone())).unwrap();
            let mut new = old.clone();
            new["oauth"] = json!({ "clientId": "canary-id", "scopes": "a" });
            store_in(&w, scope, Some(old), &new).unwrap();
            // The keys the CLI drops are back.
            assert_eq!(place.lock().get("crm").unwrap(), Some(new));
            assert_eq!(
                w.recorded("clientSecret"),
                [json!({ "clientSecret": true })]
            );
            assert!(!log(&w).contains("canary"), "in the arguments");
            let text = std::fs::read_to_string(&place.file).unwrap();
            assert!(!text.contains("canary-secret"));
        }
    }

    #[test]
    fn no_command_runs_while_the_accounts_file_is_unreadable() {
        let w = World::new();
        w.fake(json!({}));
        w.write_text("config/.claude.json", "{ nope");
        let entry = json!({ "type": "http", "url": "https://h.io", "oauth": { "clientId": "id" } });
        let error = store_in(&w, McpScope::Project, None, &entry).unwrap_err();
        assert_eq!(error.detail.unwrap()["reason"], "unreadableFile");
        let account = std::fs::read_to_string(w.path("config/.claude.json")).unwrap();
        assert_eq!(account, "{ nope");
        assert!(w.recorded("mcp").is_empty());
    }

    #[test]
    fn any_failure_puts_the_original_back() {
        let old = json!({ "type": "http", "url": "https://h.io", "timeout": 5 });
        let mut new = old.clone();
        new["oauth"] = json!({ "clientId": "id" });
        for step in ["remove", "add-json"] {
            for original in [Some(old.clone()), None] {
                if step == "remove" && original.is_none() {
                    continue;
                }
                let w = World::new();
                w.fake(json!({ "mcp": { step: "fail" } }));
                let place = Place::new(&w.spec(), McpScope::User).unwrap();
                place.lock().set("crm", original.clone()).unwrap();
                let error = store_in(&w, McpScope::User, original.clone(), &new).unwrap_err();
                assert_eq!(error.detail.unwrap()["reason"], "cliFailed");
                assert_eq!(place.lock().get("crm").unwrap(), original, "{step}");
            }
        }
    }

    #[test]
    fn an_old_cli_gets_the_entry_as_an_argument_only_without_a_value_to_hide() {
        let plain = json!({ "type": "http", "url": "https://h.io", "oauth": { "clientId": "id" } });
        let mut header = plain.clone();
        header["headers"] = json!({ "X": "canary" });
        let mut query = plain.clone();
        query["url"] = "https://h.io?k=canary".into();
        for (entry, fits) in [(plain, true), (header, false), (query, false)] {
            let w = World::new();
            w.fake(json!({ "mcp": { "oldJson": true } }));
            let result = store_in(&w, McpScope::User, None, &entry);
            assert_eq!(result.is_ok(), fits);
            if let Err(error) = result {
                assert_eq!(error.message, "Update Claude Code to save a client secret.");
                assert!(w.recorded("clientSecret").is_empty());
            }
            assert!(!log(&w).contains("canary"));
        }
    }

    #[test]
    fn a_command_that_never_ends_or_does_not_exist() {
        let missing = crate::process_util::spawn("francois-no-such-binary-9f3a2b");
        assert_eq!(run(missing, None), Ran::Missing);
        let code = |code: &str| crate::process_util::spawn("node").args(["-e", code]);
        assert_eq!(run(code("process.exit(127)"), None), Ran::Missing);
        assert_eq!(run(code("process.exit(1)"), None), Ran::Failed);
        assert_eq!(
            run(code("process.stdin.pipe(process.stdout)"), Some("é".into())),
            Ran::Done("é".into())
        );
    }
}
