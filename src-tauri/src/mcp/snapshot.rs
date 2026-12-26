//! `mcp_status`, or the config files, → the servers of the contract (FR-12 to FR-14).
//!
//! The CLI answers with clear secrets in `config`. It is read here, reduced to what may be shown, and
//! dropped: `CliServer` has no field that holds it.

use super::files::{ConfigFiles, Entry};
use super::rights::{self, Facts};
use super::{
    mask, McpAuth, McpManagedServer, McpManagerScope, McpManagerStatus, McpTool, McpTransport,
};
use serde_json::Value;

pub const STILL_STARTING: &str = "Still starting after 30 s.";
const PLUGIN_CLIENT_ID: &str = "Needs a client ID, which only its plugin can set.";
const REFUSED_HEADER: &str = "The configured Authorization header was refused.";

/// One server as the CLI reports it, without its `config`.
#[derive(Debug, Clone, PartialEq)]
pub struct CliServer {
    pub id: String,
    pub scope: McpManagerScope,
    pub status: String,
    pub error_code: Option<String>,
    pub error: Option<String>,
    pub transport: McpTransport,
    pub launch: Option<String>,
    pub host: Option<String>,
    pub has_authorization: bool,
    pub tools: Vec<McpTool>,
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn transport_of(name: Option<&str>, config: Option<&Value>) -> McpTransport {
    let declared = name.or_else(|| config.and_then(|c| text(c, "type")));
    match declared {
        Some("http" | "streamable-http") => McpTransport::Http,
        Some("sse") => McpTransport::Sse,
        Some("stdio") => McpTransport::Stdio,
        Some("claudeai-proxy") => McpTransport::Claudeai,
        Some(_) => McpTransport::Unknown,
        None if config.is_some_and(|c| c.get("url").is_some()) => McpTransport::Http,
        None if config.is_some_and(|c| c.get("command").is_some()) => McpTransport::Stdio,
        None => McpTransport::Unknown,
    }
}

fn has_authorization(config: &Value) -> bool {
    config
        .get("headers")
        .and_then(Value::as_object)
        .is_some_and(|h| h.keys().any(|k| k.eq_ignore_ascii_case("authorization")))
}

/// `plugin:<plugin>:<server>`.
fn plugin_parts(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix("plugin:")?.split_once(':')
}

fn scope_of(server: &Value, id: &str) -> McpManagerScope {
    let (scope, source) = (text(server, "scope"), text(server, "source"));
    if source == Some("plugin") {
        return McpManagerScope::Plugin;
    }
    if source == Some("claudeai") || scope == Some("claudeai") {
        return McpManagerScope::Claudeai;
    }
    match scope {
        Some("user") => McpManagerScope::User,
        Some("project") => McpManagerScope::Project,
        Some("local") => McpManagerScope::Local,
        // 2.1.63 gives no `source`.
        _ if plugin_parts(id).is_some() => McpManagerScope::Plugin,
        _ => McpManagerScope::Other,
    }
}

fn tools_of(server: &Value) -> Vec<McpTool> {
    server
        .get("tools")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|tool| {
            Some(McpTool {
                name: text(tool, "name")?.to_string(),
                description: text(tool, "description").map(str::to_string),
                read_only: tool
                    .get("annotations")
                    .and_then(|a| a.get("readOnly").or_else(|| a.get("readOnlyHint")))
                    .and_then(Value::as_bool),
            })
        })
        .collect()
}

/// `None` when the answer has no server list at all. A missing field never fails the read (FR-8).
pub fn parse_status(response: &Value) -> Option<Vec<CliServer>> {
    let servers = response.get("mcpServers")?.as_array()?;
    let secrets = mask::secrets_of(servers.iter().filter_map(|s| s.get("config")));
    let mut out: Vec<CliServer> = Vec::new();
    for server in servers {
        let Some(id) = text(server, "name") else {
            continue;
        };
        if out.iter().any(|s| s.id == id) {
            continue;
        }
        let config = server.get("config").filter(|c| c.is_object());
        let url = config.and_then(|c| text(c, "url"));
        out.push(CliServer {
            id: id.to_string(),
            scope: scope_of(server, id),
            status: text(server, "status").unwrap_or_default().to_string(),
            error_code: text(server, "error_code").map(str::to_string),
            error: text(server, "error").and_then(|e| mask::error_text(e, &secrets)),
            transport: transport_of(text(server, "transport"), config),
            launch: url.map(mask::address).or_else(|| {
                config
                    .and_then(|c| text(c, "command"))
                    .map(mask::program_only)
            }),
            host: url
                .and_then(mask::host_of)
                .or_else(|| text(server, "urlHost").map(str::to_string)),
            has_authorization: config.is_some_and(has_authorization),
            tools: tools_of(server),
        });
    }
    Some(out)
}

/// FR-15: what is known about the sign-in, given whether one was seen before.
fn auth_of(transport: McpTransport, status: McpManagerStatus, seen: bool) -> McpAuth {
    if transport == McpTransport::Stdio {
        return McpAuth::None;
    }
    match (status, seen) {
        (McpManagerStatus::Connected, true) => McpAuth::SignedIn,
        (McpManagerStatus::NeedsSignIn, true) => McpAuth::Expired,
        (McpManagerStatus::NeedsSignIn | McpManagerStatus::NeedsClientId, false) => {
            McpAuth::SignedOut
        }
        _ => McpAuth::Unknown,
    }
}

fn names_of(id: &str, scope: McpManagerScope) -> (String, Option<String>) {
    match plugin_parts(id).filter(|_| scope == McpManagerScope::Plugin) {
        Some((plugin, server)) => (server.to_string(), Some(plugin.to_string())),
        None => (id.to_string(), None),
    }
}

/// FR-13, first match wins. `overdue`: it has been `pending` for more than FR-10's 30 s.
fn status_of(cli: &CliServer, files: &ConfigFiles, overdue: bool) -> McpManagerStatus {
    if cli.scope == McpManagerScope::Project {
        if files.approvals.rejected.contains(&cli.id) {
            return McpManagerStatus::Refused;
        }
        if files.approvals.pending.contains(&cli.id) {
            return McpManagerStatus::NeedsApproval;
        }
    }
    match cli.status.as_str() {
        "pending" if !overdue => McpManagerStatus::Checking,
        "connected" => McpManagerStatus::Connected,
        "disabled" => McpManagerStatus::Off,
        "needs-auth" => McpManagerStatus::NeedsSignIn,
        "failed" if needs_client_id(cli) && cli.scope.writable().is_some() => {
            McpManagerStatus::NeedsClientId
        }
        _ => McpManagerStatus::Failed,
    }
}

fn needs_client_id(cli: &CliServer) -> bool {
    cli.error_code.as_deref() == Some("CLIENT_REGISTRATION_UNAVAILABLE")
}

fn failure_of(cli: &CliServer) -> String {
    if cli.status == "pending" {
        return STILL_STARTING.into();
    }
    if needs_client_id(cli) {
        return PLUGIN_CLIENT_ID.into();
    }
    if cli.error_code.as_deref() == Some("NETWORK_UNREACHABLE") {
        return match &cli.host {
            Some(host) => format!("Could not reach {host}."),
            None => "Could not reach the server.".into(),
        };
    }
    let refused = cli.error.as_deref().is_some_and(|e| {
        let e = e.to_ascii_lowercase();
        e.contains("401") || e.contains("unauthorized")
    });
    if cli.has_authorization && refused {
        return REFUSED_HEADER.into();
    }
    cli.error.clone().unwrap_or_else(|| "It failed.".into())
}

/// What only the core's memory knows about the servers.
pub struct Knowledge<'a> {
    /// Was a sign-in to this server seen before?
    pub signed_in: &'a dyn Fn(&str, McpManagerScope) -> bool,
    /// Has it been starting for too long?
    pub overdue: &'a dyn Fn(&str) -> bool,
}

/// The live list: the CLI's servers in its order, then the `.mcp.json` ones it was told to leave out.
pub fn live(cli: &[CliServer], files: &ConfigFiles, known: &Knowledge) -> Vec<McpManagedServer> {
    let mut out: Vec<McpManagedServer> = cli
        .iter()
        .map(|server| {
            let entry = files.entry(&server.id, server.scope);
            let status = status_of(server, files, (known.overdue)(&server.id));
            let auth = auth_of(
                server.transport,
                status,
                (known.signed_in)(&server.id, server.scope),
            );
            let (name, plugin_name) = names_of(&server.id, server.scope);
            McpManagedServer {
                id: server.id.clone(),
                name,
                plugin_name,
                scope: server.scope,
                transport: server.transport,
                // The file's line keeps `${VAR}` as written; the CLI's has it expanded.
                launch: entry
                    .and_then(|e| mask::launch_of(&e.config))
                    .or_else(|| server.launch.clone()),
                host: server.host.clone(),
                status,
                error_message: (status == McpManagerStatus::Failed).then(|| failure_of(server)),
                auth,
                tool_count: (status == McpManagerStatus::Connected)
                    .then_some(server.tools.len() as u32),
                actions: rights::actions(Facts {
                    scope: server.scope,
                    status,
                    transport: server.transport,
                    auth,
                    has_authorization: server.has_authorization
                        || entry.is_some_and(|e| has_authorization(&e.config)),
                    live: true,
                }),
            }
        })
        .collect();
    for entry in files.effective() {
        let project = entry.scope == super::McpScope::Project;
        if project && files.is_held(&entry.name) && !out.iter().any(|s| s.id == entry.name) {
            out.push(from_entry(entry, files, true));
        }
    }
    out
}

/// FR-9: the list without the CLI. No plugin, no connector, no live state.
pub fn from_files(files: &ConfigFiles) -> Vec<McpManagedServer> {
    files
        .effective()
        .into_iter()
        .map(|entry| from_entry(entry, files, false))
        .collect()
}

fn from_entry(entry: &Entry, files: &ConfigFiles, live: bool) -> McpManagedServer {
    let scope = McpManagerScope::from(entry.scope);
    let project = entry.scope == super::McpScope::Project;
    let status = if project && files.approvals.rejected.contains(&entry.name) {
        McpManagerStatus::Refused
    } else if project && files.approvals.pending.contains(&entry.name) {
        McpManagerStatus::NeedsApproval
    } else if files.disabled.contains(&entry.name) {
        McpManagerStatus::Off
    } else {
        McpManagerStatus::NotChecked
    };
    let transport = transport_of(None, Some(&entry.config));
    let auth = auth_of(transport, status, false);
    McpManagedServer {
        id: entry.name.clone(),
        name: entry.name.clone(),
        plugin_name: None,
        scope,
        transport,
        launch: mask::launch_of(&entry.config),
        host: text(&entry.config, "url").and_then(mask::host_of),
        status,
        error_message: None,
        auth,
        tool_count: None,
        actions: rights::actions(Facts {
            scope,
            status,
            transport,
            auth,
            has_authorization: has_authorization(&entry.config),
            live,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::files;
    use crate::mcp::testutil::World;
    use serde_json::json;

    fn never(_: &str, _: McpManagerScope) -> bool {
        false
    }
    const NOTHING: Knowledge = Knowledge {
        signed_in: &never,
        overdue: &|_| false,
    };

    fn build(w: &World, servers: Value, known: &Knowledge) -> Vec<McpManagedServer> {
        let cli = parse_status(&json!({ "mcpServers": servers })).unwrap();
        live(&cli, &files::read(&w.spec()), known)
    }

    #[test]
    fn every_cli_status_has_its_row() {
        let w = World::new();
        let server = |name: &str, status: &str, scope: &str, code: &str| {
            json!({ "name": name, "status": status, "scope": scope, "source": scope, "error_code": code,
                "error": "boom", "transport": "http", "config": { "type": "http", "url": "https://h.io/mcp" } })
        };
        let rows = build(
            &w,
            json!([
                server("a", "pending", "user", ""),
                server("b", "connected", "user", ""),
                server("c", "disabled", "local", ""),
                server("d", "needs-auth", "user", ""),
                server("e", "failed", "user", "CLIENT_REGISTRATION_UNAVAILABLE"),
                server(
                    "plugin:p:f",
                    "failed",
                    "plugin",
                    "CLIENT_REGISTRATION_UNAVAILABLE"
                ),
                server("g", "failed", "user", "NETWORK_UNREACHABLE"),
                server("h", "brand-new", "user", ""),
            ]),
            &NOTHING,
        );
        use McpManagerStatus::*;
        let statuses: Vec<_> = rows.iter().take(8).map(|r| r.status).collect();
        assert_eq!(
            statuses,
            [
                Checking,
                Connected,
                Off,
                NeedsSignIn,
                NeedsClientId,
                Failed,
                Failed,
                Failed
            ]
        );
        assert_eq!(rows[5].error_message.as_deref(), Some(PLUGIN_CLIENT_ID));
        assert_eq!(
            rows[6].error_message.as_deref(),
            Some("Could not reach h.io.")
        );
        assert_eq!(rows[7].error_message.as_deref(), Some("boom"));
        assert_eq!(rows[4].error_message, None);
        assert_eq!(
            (rows[5].name.as_str(), rows[5].plugin_name.as_deref()),
            ("f", Some("p"))
        );
        assert_eq!(rows[1].tool_count, Some(0));
        assert_eq!(rows[3].auth, McpAuth::SignedOut);
    }

    #[test]
    fn the_sources_and_an_old_cli_give_the_scopes() {
        let rows = parse_status(&json!({ "mcpServers": [
            { "name": "plugin:p:s", "status": "connected", "scope": "dynamic" },
            { "name": "claude.ai Figma", "status": "connected", "scope": "claudeai", "transport": "claudeai-proxy" },
            { "name": "managed", "status": "connected", "scope": "enterprise" },
            { "name": "bare", "status": "connected", "config": { "command": "/bin/srv", "args": ["canary"] }, "scope": "user" },
            { "status": "connected" },
        ]})).unwrap();
        let scopes: Vec<_> = rows.iter().map(|r| r.scope).collect();
        use McpManagerScope::*;
        assert_eq!(scopes, [Plugin, Claudeai, Other, User]);
        assert_eq!(rows[1].transport, McpTransport::Claudeai);
        assert_eq!(rows[3].transport, McpTransport::Stdio);
        assert_eq!(rows[3].launch.as_deref(), Some("srv …"));
        assert!(parse_status(&json!({})).is_none());
    }

    #[test]
    fn held_servers_are_added_once_and_never_beside_a_server_of_the_same_name() {
        let w = World::new();
        w.set_claude_json(&json!({
            "mcpServers": { "same": { "command": "user" } },
            "projects": { w.root_key(): { "hasTrustDialogAccepted": true } },
        }));
        w.write("repo/.mcp.json", &json!({ "mcpServers": {
            "new": { "type": "http", "url": "https://n.io/mcp" }, "no": { "command": "x" }, "same": { "command": "p" }
        }}));
        w.write(
            "repo/.claude/settings.local.json",
            &json!({ "disabledMcpjsonServers": ["no"] }),
        );
        let rows = build(
            &w,
            json!([{ "name": "same", "status": "connected", "scope": "user" }]),
            &NOTHING,
        );
        let of = |id: &str| rows.iter().filter(|r| r.id == id).collect::<Vec<_>>();
        assert_eq!(of("new")[0].status, McpManagerStatus::NeedsApproval);
        assert!(of("new")[0].actions.decide && !of("new")[0].actions.toggle);
        assert_eq!(of("no")[0].status, McpManagerStatus::Refused);
        assert_eq!(of("same").len(), 1);
        assert_eq!(of("same")[0].scope, McpManagerScope::User);
    }

    #[test]
    fn a_past_sign_in_tells_signed_in_from_expired() {
        let w = World::new();
        let known = Knowledge {
            signed_in: &|id, _| id != "new",
            overdue: &|id| id == "slow",
        };
        let rows = build(
            &w,
            json!([
                { "name": "in", "status": "connected", "scope": "user", "transport": "http" },
                { "name": "gone", "status": "needs-auth", "scope": "user", "transport": "http" },
                { "name": "new", "status": "connected", "scope": "user", "transport": "http" },
                { "name": "local", "status": "connected", "scope": "user", "transport": "stdio" },
                { "name": "slow", "status": "pending", "scope": "user", "transport": "stdio" },
            ]),
            &known,
        );
        let auths: Vec<_> = rows.iter().take(4).map(|r| r.auth).collect();
        assert_eq!(
            auths,
            [
                McpAuth::SignedIn,
                McpAuth::Expired,
                McpAuth::Unknown,
                McpAuth::None
            ]
        );
        assert_eq!(rows[4].status, McpManagerStatus::Failed);
        assert_eq!(rows[4].error_message.as_deref(), Some(STILL_STARTING));
    }

    #[test]
    fn no_secret_of_the_config_reaches_a_server() {
        let w = World::new();
        w.set_claude_json(&json!({
            "mcpServers": { "h": { "type": "http", "url": "https://h.io/mcp?team=${TEAM}" } },
            "projects": { w.root_key(): { "hasTrustDialogAccepted": true } },
        }));
        let cli = parse_status(&json!({ "mcpServers": [
            { "name": "h", "status": "failed", "scope": "user", "transport": "http",
              "error": "HTTP 401 for canary-bearer at https://h.io/mcp?team=canary-team",
              "config": { "type": "http", "url": "https://h.io/mcp?team=canary-team",
                "headers": { "Authorization": "Bearer canary-bearer" },
                "oauth": { "clientId": "canary-client", "callbackPort": 1 } } },
            { "name": "s", "status": "failed", "scope": "dynamic", "transport": "stdio", "error": "canary-env canary-arg",
              "config": { "command": "/opt/srv", "args": ["--token", "canary-arg"], "env": { "K": "canary-env" } } },
        ]})).unwrap();
        assert!(!format!("{cli:?}").contains("canary"));
        let rows = live(&cli, &files::read(&w.spec()), &NOTHING);
        let json = serde_json::to_string(&rows).unwrap();
        assert!(!json.contains("canary"), "{json}");
        assert_eq!(rows[0].error_message.as_deref(), Some(REFUSED_HEADER));
        assert_eq!(
            rows[0].launch.as_deref(),
            Some("https://h.io/mcp?team=••••")
        );
        assert!(!rows[0].actions.sign_out);
        assert_eq!(rows[1].launch.as_deref(), Some("srv …"));
    }

    #[test]
    fn the_files_alone_give_scopes_states_and_file_rights() {
        let w = World::new();
        w.set_claude_json(&json!({
            "mcpServers": { "u": { "type": "sse", "url": "https://u.io" }, "o": { "command": "x" } },
            "projects": { w.root_key(): { "disabledMcpServers": ["o"] } },
        }));
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "p": { "command": "y" } } }),
        );
        let rows = from_files(&files::read(&w.spec()));
        let of = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!(of("u").status, McpManagerStatus::NotChecked);
        assert_eq!(of("u").transport, McpTransport::Sse);
        assert_eq!(of("o").status, McpManagerStatus::Off);
        assert_eq!(of("p").status, McpManagerStatus::NeedsApproval);
        assert!(of("p").actions.decide && of("o").actions.edit && !of("o").actions.toggle);
    }
}
