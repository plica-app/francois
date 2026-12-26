//! Adding and editing a server (FR-45 to FR-50), and `mcp_attach` (FR-56).
//!
//! `edit/definition.rs` turns what was typed into an entry; `write.rs` puts it in the file.

mod definition;
#[cfg(test)]
mod tests;

use super::app::{hub_of, resolve, spec_of_session};
use super::commands::{record_decision, unreadable};
use super::context::{Context, Hub};
use super::files::{self, ConfigFiles, Entry};
use super::notify::{self, Change};
use super::sign_in::mcp_sign_in_cancel;
use super::sign_out::sign_out;
use super::write::Place;
use super::{
    client_secret, command_line, mask, McpActions, McpAddServerInput, McpAddServerResult,
    McpDecision, McpEditForm, McpErrorDetail, McpField, McpFieldValue, McpInputField,
    McpInputProblem, McpManagedServer, McpManagerScope, McpManagerStatus, McpScope,
    McpServerDefinition, McpServerInput, McpServerPatch, McpSignInCancelInput,
    McpSignInCancelReason, McpSnapshot, McpTarget, McpTransport, McpUpdateServerInput,
    McpUpdateServerResult, Sensitive,
};
use crate::ipc::{blocking, ok, AppError, IpcResult};
use crate::session;
use serde_json::{Map, Value};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

pub(super) use definition::address;

pub(super) fn answer<T: serde::Serialize>(result: Result<T, AppError>) -> IpcResult<T> {
    match result {
        Ok(data) => ok(data),
        Err(e) => e.into(),
    }
}

/// francois:mcp:addServer
#[tauri::command]
pub async fn mcp_add_server(
    app: AppHandle,
    input: McpAddServerInput,
) -> IpcResult<McpAddServerResult> {
    blocking(move || {
        answer(resolve(&app, &input.target).and_then(|(hub, context)| {
            add(&hub, &context, &input.name, input.scope, &input.definition)?;
            announce(&app, &hub, &context, &input.name, input.scope, true);
            Ok(McpAddServerResult {
                server_id: input.name,
            })
        }))
    })
    .await
}

/// francois:mcp:editForm
#[tauri::command]
pub async fn mcp_edit_form(app: AppHandle, input: McpServerInput) -> IpcResult<McpEditForm> {
    blocking(move || {
        answer(
            resolve(&app, &input.target)
                .and_then(|(hub, context)| form(&hub, &context, &input.server_id)),
        )
    })
    .await
}

/// francois:mcp:updateServer
#[tauri::command]
pub async fn mcp_update_server(
    app: AppHandle,
    input: McpUpdateServerInput,
) -> IpcResult<McpUpdateServerResult> {
    blocking(move || {
        answer(resolve(&app, &input.target).and_then(|(hub, context)| {
            let id = &input.server_id;
            let done = update(&hub, &context, id, &input.patch, &canceller(&app))?;
            if let Some(scope) = done.changed {
                announce(&app, &hub, &context, id, scope, done.starts);
            }
            Ok(McpUpdateServerResult {
                sign_in_lost: done.sign_in_lost,
            })
        }))
    })
    .await
}

// ---------- shared with `remove` and `toggle` ----------

/// Ends a sign-in, by its id.
pub(super) type Cancel<'a> = &'a dyn Fn(&str);

/// Only from the blocking pool: it waits for the sign-in's own command.
pub(super) fn canceller(app: &AppHandle) -> impl Fn(&str) + '_ {
    |sign_in_id| {
        let input = McpSignInCancelInput {
            sign_in_id: sign_in_id.into(),
            reason: McpSignInCancelReason::User,
        };
        tauri::async_runtime::block_on(mcp_sign_in_cancel(app.clone(), input));
    }
}

/// §7: a server turned off, edited or removed while it waits for the browser.
pub(super) fn end_sign_ins(context: &Context, server_id: &str, cancel: Cancel) {
    let sign_ins = context.snapshot().map(|s| s.sign_ins).unwrap_or_default();
    for sign_in in sign_ins.iter().filter(|s| s.server_id == server_id) {
        cancel(&sign_in.id);
    }
}

/// `mcp_clear_auth` before the entry changes, while Claude Code still finds the token. A failure does
/// not hold up the change: the token left behind belongs to an address nobody uses any more.
pub(super) fn sign_out_first(hub: &Arc<Hub>, context: &Arc<Context>, server: &McpManagedServer) {
    if server.actions.sign_out {
        if let Err(e) = sign_out(hub, context, &server.id) {
            eprintln!("mcp: no sign-out before a change: {:?}", e.code);
        }
    }
}

/// The server and its entry on disk, if the scope allows the action.
pub(super) fn locate<'a>(
    snapshot: &McpSnapshot,
    files: &'a ConfigFiles,
    server_id: &str,
    allowed: fn(&McpActions) -> bool,
) -> Result<(McpManagedServer, &'a Entry), AppError> {
    let missing = || match &files.unreadable {
        Some(file) => unreadable(file),
        None => McpErrorDetail::ServerNotFound.into_error(),
    };
    let server = snapshot.server(server_id).ok_or_else(missing)?;
    if !allowed(&server.actions) {
        return Err(McpErrorDetail::NotAllowed.into_error());
    }
    let entry = files.entry(server_id, server.scope).ok_or_else(missing)?;
    Ok((server.clone(), entry))
}

/// What must not start and what is declared are both fixed when a process is opened. A list nobody
/// watches is read again when it is next opened.
fn reopen_if_watched(hub: &Arc<Hub>, context: &Arc<Context>) {
    if context.is_watched() {
        hub.reopen(context);
    }
}

/// The other open lists get a new process, wherever the entry shows.
pub(super) fn refresh_others(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    id: &str,
    scope: McpManagerScope,
) {
    let (hub, from, id) = (hub.clone(), context.clone(), id.to_string());
    // `SignedOut` is the change that always reopens, in every folder for a user server.
    std::thread::spawn(move || notify::update_contexts(&hub, &from, &id, scope, Change::SignedOut));
}

/// `starts`: the sessions show *Starts next turn*.
fn announce(
    app: &AppHandle,
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    id: &str,
    scope: McpScope,
    starts: bool,
) {
    let scope = scope.into();
    if starts {
        let engine = app.state::<session::Engine>();
        let spec_of = |row: &session::McpSessionRow| spec_of_session(app, row);
        let change = Change::SignedIn; // `approved`, in every folder for a user server
        for event in notify::update_sessions(&engine, &context.spec, spec_of, id, scope, change) {
            session::emit(app, event);
        }
    }
    refresh_others(hub, context, id, scope);
}

// ---------- add ----------

pub fn add(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    name: &str,
    scope: McpScope,
    typed: &McpServerDefinition,
) -> Result<(), AppError> {
    let spec = &context.spec;
    if !spec.claude {
        return Err(McpErrorDetail::NotAllowed.into_error());
    }
    definition::name(name)?;
    let config = definition::build(typed, scope)?;
    let secret = match typed {
        McpServerDefinition::Http { oauth, .. } | McpServerDefinition::Sse { oauth, .. } => {
            definition::client_secret(oauth.as_ref())
        }
        McpServerDefinition::Stdio { .. } => None,
    };

    let _lease = hub.lease(context);
    let taken = || {
        let (field, problem) = (McpInputField::Name, McpInputProblem::Taken);
        definition::refuse(field, problem, None, "A server already has this name.")
    };
    let same = |other: &str| other.eq_ignore_ascii_case(name);
    let listed = hub.current(context);
    if listed.servers.iter().any(|s| same(&s.name) || same(&s.id))
        // One hidden by another scope is not in the list.
        || files::read(spec).entries.iter().any(|e| same(&e.name))
    {
        return Err(taken());
    }

    let place = Place::new(spec, scope)?;
    let file = place.lock();
    match secret {
        Some(secret) => client_secret::store(hub, spec, &file, name, None, &config, secret)?,
        None => file.servers(|servers| {
            if servers.keys().any(|k| same(k)) {
                return Err(taken());
            }
            servers.insert(name.to_string(), config);
            Ok(())
        })?,
    }
    drop(file);
    if scope == McpScope::Project {
        // FR-54: whoever typed it has approved it. Otherwise it is there and *Needs approval*.
        if let Err(e) = record_decision(spec, name, McpDecision::Approve) {
            eprintln!("mcp: a new server is not approved: {:?}", e.code);
        }
    }
    reopen_if_watched(hub, context);
    Ok(())
}

// ---------- edit ----------

pub fn form(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
) -> Result<McpEditForm, AppError> {
    let _lease = hub.lease(context);
    let snapshot = hub.current(context);
    let files = files::read(&context.spec);
    let (_, entry) = locate(&snapshot, &files, server_id, |a| a.edit)?;
    let config = &entry.config;
    let transport =
        definition::transport_of(config).ok_or_else(|| McpErrorDetail::NotAllowed.into_error())?;
    let launch = mask::launch_of(config).unwrap_or_default();
    let masked = launch.contains(mask::MASK);
    let (url, command) = match transport {
        McpTransport::Stdio if masked => (None, Some(launch)),
        // Nothing to hide: the line with its quotes, so that saving it gives the same arguments.
        McpTransport::Stdio => (None, Some(line_of(config))),
        _ => (Some(launch), None),
    };
    let oauth = |key: &str| config.get("oauth").and_then(|o| o.get(key));
    Ok(McpEditForm {
        server_id: server_id.into(),
        scope: entry.scope,
        transport,
        url,
        command,
        masked,
        headers: definition::stored(config, "headers"),
        env: definition::stored(config, "env"),
        has_client_id: oauth("clientId")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty()),
        callback_port: oauth("callbackPort")
            .and_then(Value::as_u64)
            .and_then(|port| u32::try_from(port).ok()),
    })
}

fn line_of(config: &Value) -> String {
    let args = config.get("args").and_then(Value::as_array);
    let words = config
        .get("command")
        .into_iter()
        .chain(args.into_iter().flatten());
    command_line::join(words.filter_map(Value::as_str))
}

#[derive(Debug, PartialEq)]
pub struct Updated {
    /// The scope of the entry; `None` when it was already so.
    pub changed: Option<McpScope>,
    pub sign_in_lost: bool,
    /// Not turned off, refused or waiting for an approval.
    pub starts: bool,
}

pub fn update(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
    patch: &McpServerPatch,
    cancel: Cancel,
) -> Result<Updated, AppError> {
    let spec = &context.spec;
    let _lease = hub.lease(context);
    let snapshot = hub.current(context);
    let files = files::read(spec);
    let (mut server, entry) = locate(&snapshot, &files, server_id, |a| a.edit)?;
    let next = definition::patched(&entry.config, patch, entry.scope)?;
    let secret = definition::client_secret(patch.oauth.as_ref());
    let off = [
        McpManagerStatus::Off,
        McpManagerStatus::Refused,
        McpManagerStatus::NeedsApproval,
    ];
    let mut done = Updated {
        changed: None,
        // Storing a secret goes through `claude mcp remove`, which erases the token.
        sign_in_lost: secret.is_some() || definition::identity_changed(&entry.config, &next),
        starts: !off.contains(&server.status),
    };
    if next == entry.config && secret.is_none() {
        return Ok(done);
    }
    if secret.is_some() {
        client_secret::account_file_reads(spec)?;
    }

    end_sign_ins(context, server_id, cancel);
    if done.sign_in_lost {
        // Just opened, it may still be connecting: its sign-in is known once it has settled.
        if let Some(settled) = hub.settle(context, server_id).server(server_id) {
            server = settled.clone();
        }
        sign_out_first(hub, context, &server);
        hub.forget_sign_in(context, server_id);
    }

    let place = Place::of(spec, entry);
    let file = place.lock();
    // As it is now: signing out took a while, and the user may have the file open.
    let gone = || McpErrorDetail::ServerNotFound.into_error();
    let now = file.get(server_id)?.ok_or_else(gone)?;
    let next = definition::patched(&now, patch, entry.scope)?;
    match secret {
        Some(secret) => {
            client_secret::store(hub, spec, &file, server_id, Some(now), &next, secret)?
        }
        None => file.set(server_id, Some(next))?,
    }
    drop(file);
    done.changed = Some(entry.scope);
    reopen_if_watched(hub, context);
    Ok(done)
}

// ---------- the session command ----------

/// francois:mcp:attach (mcp-panel), until MC-9 replaces its overlay.
#[tauri::command]
pub async fn mcp_attach(app: AppHandle, session_id: String, entry: Value) -> IpcResult<Option<()>> {
    blocking(move || answer(attach_in_session(&app, &session_id, &entry).map(|()| None))).await
}

fn attach_in_session(app: &AppHandle, session_id: &str, entry: &Value) -> Result<(), AppError> {
    let engine = app.state::<session::Engine>();
    if let Some(native) = session::native_mcp_attach(app, &engine, session_id, entry) {
        return native;
    }
    let target = McpTarget::Session {
        session_id: session_id.into(),
    };
    let hub = hub_of(app)?;
    let (_, context) = resolve(app, &target)?;
    let (name, scope, typed) = attachment(entry);
    add(&hub, &context, &name, scope, &typed)?;
    announce(app, &hub, &context, &name, scope, true);
    Ok(())
}

/// An `McpAttachRequest`. The overlay has no scope to choose: a secret goes to the local one, never
/// to `.mcp.json` (FR-56).
fn attachment(entry: &Value) -> (String, McpScope, McpServerDefinition) {
    let text = |key: &str| {
        let text = entry.get(key).and_then(Value::as_str).unwrap_or_default();
        text.trim().to_string()
    };
    let secrets = entry.get("secretParams").and_then(Value::as_object);
    let fields: Vec<McpField> = secrets
        .unwrap_or(&Map::new())
        .iter()
        .map(|(name, value)| McpField {
            name: name.clone(),
            value: McpFieldValue::Secret {
                value: Sensitive::new(value.as_str().unwrap_or_default()),
            },
        })
        .collect();
    let private = !fields.is_empty();
    let typed = if text("transport") == "http" {
        McpServerDefinition::Http {
            url: Sensitive::new(text("url")),
            headers: fields,
            oauth: None,
        }
    } else {
        McpServerDefinition::Stdio {
            command: Sensitive::new(text("command")),
            env: fields,
        }
    };
    let scope = if private || definition::launch_has_secret(&typed) {
        McpScope::Local
    } else {
        McpScope::Project
    };
    (text("name"), scope, typed)
}
