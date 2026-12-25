//! What was typed → an entry of a config file, checked first (FR-46 to FR-48, FR-50).
//!
//! No message here quotes a value, and an invalid header or variable name is not quoted either: it
//! may be a whole `Name: value` line pasted in the wrong field.

use crate::ipc::AppError;
use crate::mcp::command_line;
use crate::mcp::{
    mask, McpField, McpFieldValue, McpInputErrorDetail, McpInputField, McpInputProblem,
    McpOAuthInput, McpScope, McpServerDefinition, McpServerPatch, McpStoredField, McpStoredValue,
    McpTransport,
};
use serde_json::{json, Map, Value};

/// Never in `.mcp.json`, even when the user says they are not secrets (FR-46).
const ALWAYS_SECRET: [&str; 3] = ["authorization", "proxy-authorization", "cookie"];
const SHARED: &str =
    "This looks like a secret, and .mcp.json is shared. Use a variable, or keep the server to yourself.";

pub fn refuse(
    field: McpInputField,
    problem: McpInputProblem,
    item: Option<&str>,
    message: &str,
) -> AppError {
    McpInputErrorDetail {
        field,
        problem,
        item: item.map(str::to_string),
    }
    .into_error(message)
}

// ---------- name, address, command ----------

pub fn name(text: &str) -> Result<(), AppError> {
    let field = McpInputField::Name;
    if text.is_empty() {
        let required = McpInputProblem::Required;
        return Err(refuse(field, required, None, "Give the server a name."));
    }
    let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if text.len() > 64 || !text.chars().all(fits) {
        let message = "Use 1 to 64 letters, digits, - or _.";
        return Err(refuse(field, McpInputProblem::Invalid, None, message));
    }
    Ok(())
}

/// `http` or `https`, with a host, without user or password.
pub fn address(text: &str) -> Result<String, AppError> {
    let refuse = |problem, message: &str| Err(refuse(McpInputField::Url, problem, None, message));
    let text = text.trim();
    if text.is_empty() {
        return refuse(McpInputProblem::Required, "Give the server's address.");
    }
    if text.contains(mask::MASK) {
        let message = "Part of this address is hidden. Type it again in full.";
        return refuse(McpInputProblem::Masked, message);
    }
    let invalid =
        "Use an address that starts with https:// or http://, without a user or password.";
    // The parser drops tabs and line breaks, and repairs `http:host`: the file would keep them.
    let clean = !text.contains(|c: char| c.is_whitespace() || c.is_control());
    match url::Url::parse(text) {
        Ok(url)
            if clean
                && matches!(url.scheme(), "http" | "https")
                && text.contains("://")
                && url.host_str().is_some_and(|h| !h.is_empty())
                && url.username().is_empty()
                && url.password().is_none() =>
        {
            Ok(text.to_string())
        }
        _ => refuse(McpInputProblem::Invalid, invalid),
    }
}

/// The program, then its arguments.
fn command(text: &str) -> Result<(String, Vec<String>), AppError> {
    let refuse =
        |problem, message: &str| Err(refuse(McpInputField::Command, problem, None, message));
    if text.contains(mask::MASK) {
        let message = "Part of this command is hidden. Type it again in full.";
        return refuse(McpInputProblem::Masked, message);
    }
    if text.contains('\0') {
        return refuse(
            McpInputProblem::Invalid,
            "This command holds a character that is not allowed.",
        );
    }
    let Ok(mut words) = command_line::split(text) else {
        return refuse(McpInputProblem::Invalid, "A quote is not closed.");
    };
    if words
        .first()
        .is_none_or(|program| program.trim().is_empty())
    {
        return refuse(McpInputProblem::Required, "Give the command to run.");
    }
    let program = words.remove(0);
    Ok((program, words))
}

// ---------- secrets in a shared file ----------

fn has_variable(text: &str) -> bool {
    text.split("${").skip(1).any(|rest| {
        rest.split_once('}')
            .is_some_and(|(name, _)| is_variable(name))
    })
}

/// Words that say what a value is about, not that it is a secret: `--auth-mode`, `--key-file`.
const DESCRIBES: [&str; 18] = [
    "mode", "type", "url", "uri", "file", "path", "dir", "method", "provider", "host", "port",
    "server", "name", "ttl", "timeout", "limit", "scheme", "endpoint",
];

/// The mask looks for `key` or `auth` anywhere in a name, which costs nothing. A refusal reads whole
/// words: `--keyspace`, `--author` and `--max-tokens` hold no secret.
fn names_a_secret(name: &str) -> bool {
    if !mask::is_secret_name(name) {
        return false;
    }
    let mut spaced = String::new();
    let mut lower = false;
    for c in name.chars() {
        if c.is_ascii_uppercase() && lower {
            spaced.push('-');
        }
        lower = c.is_ascii_lowercase();
        spaced.push(c.to_ascii_lowercase());
    }
    let words: Vec<&str> = spaced
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if matches!(words.first(), Some(&("no" | "max" | "min")))
        || words.last().is_some_and(|w| DESCRIBES.contains(w))
    {
        return false;
    }
    let ends = [
        "key",
        "keys",
        "token",
        "tokens",
        "secret",
        "secrets",
        "password",
        "passwd",
        "passphrase",
        "credential",
        "credentials",
    ];
    words.iter().any(|word| {
        matches!(*word, "pass" | "auth" | "authorization") || ends.iter().any(|e| word.ends_with(e))
    })
}

/// A long run of mixed letters and digits, as tokens have. `mcp-server-postgres16-extended` has none.
fn looks_random(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric()).any(|run| {
        let word = run.trim_end_matches(|c: char| c.is_ascii_digit());
        run.chars().count() > 8
            && run.chars().any(|c| c.is_ascii_digit())
            && word.chars().any(char::is_alphabetic)
            // A word and its version or year, `postgres16`, is still a word.
            && (run.len() - word.len() > 4 || !word.chars().all(char::is_alphabetic))
    })
}

/// Text the mask would hide for its length alone, put out of its sight.
fn without_long_names(text: &str) -> &str {
    if text.is_empty() || text.contains(['@', ':']) || looks_random(text) {
        text
    } else {
        "x"
    }
}

/// Narrower than the launch line's mask, which hides every query value: `?project=abc` may be shared.
fn address_has_secret(url: &str) -> bool {
    let (rest, fragment) = url.split_once('#').unwrap_or((url, ""));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let opaque = |value: &str| {
        let value = without_long_names(value);
        mask::address(&format!("https://h/{value}")).contains(mask::MASK)
    };
    let path: Vec<&str> = rest
        .split('/')
        .filter(|s| !has_variable(s))
        .map(without_long_names)
        .collect();
    mask::address(&path.join("/")).contains(mask::MASK)
        || opaque(fragment)
        || query.split('&').any(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or(("", pair));
            !value.is_empty() && !has_variable(value) && (names_a_secret(name) || opaque(value))
        })
}

fn is_shareable_address(text: &str) -> bool {
    (text.starts_with("http://") || text.starts_with("https://")) && !address_has_secret(text)
}

/// One word of the line, with what may be shared put out of the mask's sight.
fn shareable(word: &str) -> String {
    let Some(at) = word
        .find(['=', ':'])
        .filter(|_| !is_shareable_address(word))
    else {
        return match word {
            _ if is_shareable_address(word) => "x".into(),
            _ if word.starts_with('-') && mask::is_secret_name(word) && !names_a_secret(word) => {
                "--x".into()
            }
            _ if word.starts_with('-') => word.into(),
            _ => without_long_names(word).into(),
        };
    };
    let (name, rest) = (&word[..at], &word[at + 1..]);
    let name = match names_a_secret(name) || !mask::is_secret_name(name) {
        true => name,
        false => "x",
    };
    let value = match is_shareable_address(rest) && !names_a_secret(name) {
        true => "x",
        false => without_long_names(rest),
    };
    format!("{name}{}{value}", &word[at..=at])
}

fn command_has_secret(program: &str, args: &[String]) -> bool {
    let simple = |arg: &str| {
        let words: Vec<String> = arg.split_whitespace().map(shareable).collect();
        words.join(" ")
    };
    let mut shown: Vec<String> = Vec::new();
    for arg in args {
        if has_variable(arg) {
            // `--token ${TOKEN}`: the flag has nothing left to hide.
            if shown.last().is_some_and(|flag| flag.starts_with('-')) {
                shown.pop();
            }
        } else {
            shown.push(simple(arg));
        }
    }
    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
    mask::command_line(&simple(program), &shown).contains(mask::MASK)
}

/// Would this definition put a secret in the address or the command line? `mcp_attach` has no scope
/// to offer, so it asks first.
pub fn launch_has_secret(definition: &McpServerDefinition) -> bool {
    match definition {
        McpServerDefinition::Http { url, .. } | McpServerDefinition::Sse { url, .. } => {
            address_has_secret(url.expose())
        }
        McpServerDefinition::Stdio { command, .. } => command_line::split(command.expose())
            .ok()
            .and_then(|words| {
                let (program, args) = words.split_first()?;
                Some(command_has_secret(program, args))
            })
            .unwrap_or(false),
    }
}

// ---------- headers and variables ----------

fn is_variable(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn same_name(field: McpInputField, a: &str, b: &str) -> bool {
    a == b || (field == McpInputField::Headers && a.eq_ignore_ascii_case(b))
}

fn name_fits(field: McpInputField, name: &str) -> bool {
    let ok = |c: char| match field {
        McpInputField::Headers => c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c),
        _ => !c.is_control() && !c.is_whitespace() && c != '=',
    };
    !name.is_empty() && name.chars().all(ok)
}

/// The whole new list. `stored` is what `keep` refers to.
fn values(
    field: McpInputField,
    fields: &[McpField],
    scope: McpScope,
    stored: Option<&Map<String, Value>>,
) -> Result<Map<String, Value>, AppError> {
    use McpInputProblem as P;
    let mut out = Map::new();
    for f in fields {
        let name = f.name.trim();
        if name.is_empty() {
            return Err(refuse(field, P::Required, None, "Give every value a name."));
        }
        if !name_fits(field, name) {
            return Err(refuse(
                field,
                P::Invalid,
                None,
                "One of these names is not valid.",
            ));
        }
        let no = |problem, message: &str| Err(refuse(field, problem, Some(name), message));
        if out.keys().any(|k| same_name(field, k, name)) {
            return no(P::Invalid, "This name is there twice.");
        }
        let shared = scope == McpScope::Project;
        let always = field == McpInputField::Headers
            && ALWAYS_SECRET.iter().any(|h| name.eq_ignore_ascii_case(h));
        let value = match &f.value {
            McpFieldValue::Secret { .. } if shared => return no(P::SecretInProject, SHARED),
            McpFieldValue::Plain { .. } if shared && always => {
                return no(P::SecretInProject, SHARED)
            }
            McpFieldValue::Secret { value } if value.expose().trim().is_empty() => {
                return no(P::Required, "Type a value.")
            }
            McpFieldValue::Secret { value } | McpFieldValue::Plain { value } => {
                if value.expose().contains(['\r', '\n', '\0']) {
                    return no(P::Invalid, "A value holds one line only.");
                }
                Value::from(value.expose())
            }
            McpFieldValue::Variable { variable } => {
                if !is_variable(variable) {
                    return no(
                        P::Invalid,
                        "Use letters, digits and _ for the variable's name.",
                    );
                }
                Value::from(format!("${{{variable}}}"))
            }
            McpFieldValue::Keep => {
                let kept = stored.and_then(|s| {
                    s.get(name).or_else(|| {
                        s.iter()
                            .find(|(k, _)| same_name(field, k, name))
                            .map(|(_, v)| v)
                    })
                });
                match kept {
                    Some(value) => value.clone(),
                    None => {
                        return no(
                            P::Required,
                            "Nothing is stored for this name. Type a value.",
                        )
                    }
                }
            }
        };
        out.insert(name.to_string(), value);
    }
    Ok(out)
}

/// By name only: a value is never returned.
pub fn stored(config: &Value, key: &str) -> Vec<McpStoredField> {
    let variable = |value: &Value| {
        let name = value.as_str()?.strip_prefix("${")?.strip_suffix('}')?;
        is_variable(name).then(|| name.to_string())
    };
    let values = config.get(key).and_then(Value::as_object);
    values
        .into_iter()
        .flatten()
        .map(|(name, value)| McpStoredField {
            name: name.clone(),
            value: match variable(value) {
                Some(variable) => McpStoredValue::Variable { variable },
                None => McpStoredValue::Stored,
            },
        })
        .collect()
}

// ---------- the whole entry ----------

/// The client secret typed, if any: it goes to Claude Code and never into the entry (FR-49).
pub fn client_secret(oauth: Option<&McpOAuthInput>) -> Option<&str> {
    let secret = oauth?.client_secret.as_ref()?.expose().trim();
    (!secret.is_empty()).then_some(secret)
}

/// Other keys of `oauth` stay. An empty field counts as left alone.
fn set_oauth(config: &mut Map<String, Value>, input: &McpOAuthInput) -> Result<(), AppError> {
    use McpInputField as F;
    use McpInputProblem as P;
    let mut oauth = match config.get("oauth") {
        Some(Value::Object(oauth)) => oauth.clone(),
        _ => Map::new(),
    };
    let one_line = |text: &str| !text.contains(char::is_control);
    if let Some(id) = &input.client_id {
        let id = id.expose().trim();
        if !one_line(id) {
            return Err(refuse(
                F::ClientId,
                P::Invalid,
                None,
                "This client ID is not valid.",
            ));
        }
        if !id.is_empty() {
            oauth.insert("clientId".into(), id.into());
        }
    }
    if let Some(port) = input.callback_port {
        if !(1024..=65535).contains(&port) {
            let message = "Use a port from 1024 to 65535.";
            return Err(refuse(F::CallbackPort, P::Invalid, None, message));
        }
        oauth.insert("callbackPort".into(), port.into());
    }
    if let Some(secret) = client_secret(Some(input)) {
        if !one_line(secret) {
            let message = "This client secret is not valid.";
            return Err(refuse(F::ClientSecret, P::Invalid, None, message));
        }
        if !oauth.contains_key("clientId") {
            let message = "A client secret needs its client ID.";
            return Err(refuse(F::ClientId, P::Required, None, message));
        }
    }
    if !oauth.is_empty() {
        config.insert("oauth".into(), Value::Object(oauth));
    }
    Ok(())
}

fn set_address(
    config: &mut Map<String, Value>,
    url: &str,
    scope: McpScope,
) -> Result<(), AppError> {
    let url = address(url)?;
    let unchanged = config.get("url").and_then(Value::as_str) == Some(&url);
    if !unchanged && scope == McpScope::Project && address_has_secret(&url) {
        let problem = McpInputProblem::SecretInProject;
        return Err(refuse(McpInputField::Url, problem, None, SHARED));
    }
    config.insert("url".into(), url.into());
    Ok(())
}

fn set_command(
    config: &mut Map<String, Value>,
    line: &str,
    scope: McpScope,
) -> Result<(), AppError> {
    let (program, args) = command(line)?;
    let next = (json!(program), json!(args));
    let args_now = config.get("args").cloned().unwrap_or_else(|| json!([]));
    if config.get("command") == Some(&next.0) && args_now == next.1 {
        return Ok(());
    }
    if scope == McpScope::Project && command_has_secret(&program, &args) {
        let problem = McpInputProblem::SecretInProject;
        return Err(refuse(McpInputField::Command, problem, None, SHARED));
    }
    config.insert("command".into(), next.0);
    config.insert("args".into(), next.1);
    Ok(())
}

pub fn build(definition: &McpServerDefinition, scope: McpScope) -> Result<Value, AppError> {
    let mut config = Map::new();
    let (kind, url, fields, oauth) = match definition {
        McpServerDefinition::Stdio { command, env } => {
            config.insert("type".into(), "stdio".into());
            set_command(&mut config, command.expose(), scope)?;
            let env = values(McpInputField::Env, env, scope, None)?;
            if !env.is_empty() {
                config.insert("env".into(), Value::Object(env));
            }
            return Ok(Value::Object(config));
        }
        McpServerDefinition::Http {
            url,
            headers,
            oauth,
        } => ("http", url, headers, oauth),
        McpServerDefinition::Sse {
            url,
            headers,
            oauth,
        } => ("sse", url, headers, oauth),
    };
    config.insert("type".into(), kind.into());
    set_address(&mut config, url.expose(), scope)?;
    let headers = values(McpInputField::Headers, fields, scope, None)?;
    if !headers.is_empty() {
        config.insert("headers".into(), Value::Object(headers));
    }
    if let Some(oauth) = oauth {
        set_oauth(&mut config, oauth)?;
    }
    Ok(Value::Object(config))
}

/// `None`: a transport Francois has no form for.
pub fn transport_of(config: &Value) -> Option<McpTransport> {
    let has = |key: &str| config.get(key).is_some_and(Value::is_string);
    match config.get("type").and_then(Value::as_str) {
        Some("sse") if has("url") => Some(McpTransport::Sse),
        None | Some("http" | "streamable-http") if has("url") => Some(McpTransport::Http),
        None | Some("stdio") if has("command") => Some(McpTransport::Stdio),
        _ => None,
    }
}

/// The entry once edited: what the patch does not name stays as it is, unknown keys included.
pub fn patched(entry: &Value, patch: &McpServerPatch, scope: McpScope) -> Result<Value, AppError> {
    use McpInputField as F;
    let stdio = transport_of(entry) == Some(McpTransport::Stdio);
    let foreign = |field| {
        let message = "This server has no such field.";
        Err(refuse(field, McpInputProblem::Invalid, None, message))
    };
    let mut config = entry.as_object().cloned().unwrap_or_default();
    if let Some(url) = &patch.url {
        if stdio {
            return foreign(F::Url);
        }
        set_address(&mut config, url.expose(), scope)?;
    }
    if let Some(line) = &patch.command {
        if !stdio {
            return foreign(F::Command);
        }
        set_command(&mut config, line.expose(), scope)?;
    }
    for (key, field, fields, fits) in [
        ("headers", F::Headers, &patch.headers, !stdio),
        ("env", F::Env, &patch.env, stdio),
    ] {
        let Some(fields) = fields else {
            continue;
        };
        if !fits && !fields.is_empty() {
            return foreign(field);
        }
        let now = config.get(key).and_then(Value::as_object);
        let next = values(field, fields, scope, now)?;
        // The same values in another order are the same: Claude Code may tell them apart.
        if next == now.cloned().unwrap_or_default() {
            continue;
        }
        if next.is_empty() {
            config.shift_remove(key);
        } else {
            config.insert(key.into(), Value::Object(next));
        }
    }
    if let Some(oauth) = &patch.oauth {
        if stdio && *oauth != McpOAuthInput::default() {
            return foreign(F::ClientId);
        }
        set_oauth(&mut config, oauth)?;
    }
    Ok(Value::Object(config))
}

/// What Claude Code recognises a sign-in by: an edit of these loses it (FR-50).
pub fn identity_changed(before: &Value, after: &Value) -> bool {
    let of = |config: &Value| {
        let headers = config.get("headers").and_then(Value::as_object).cloned();
        (config.get("url").cloned(), headers.unwrap_or_default())
    };
    of(before) != of(after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::ErrorCode;

    fn define(v: Value) -> McpServerDefinition {
        serde_json::from_value(v).unwrap()
    }
    fn patch(v: Value) -> McpServerPatch {
        serde_json::from_value(v).unwrap()
    }
    fn detail(error: AppError) -> Value {
        assert_eq!(error.code, ErrorCode::InvalidInput);
        assert!(!format!("{error:?}").contains("canary"));
        error.detail.unwrap()
    }
    fn problem<T: std::fmt::Debug>(result: Result<T, AppError>) -> (String, String) {
        let d = detail(result.unwrap_err());
        let text = |k: &str| d[k].as_str().unwrap().to_string();
        (text("field"), text("problem"))
    }
    fn pair(field: &str, problem: &str) -> (String, String) {
        (field.into(), problem.into())
    }

    #[test]
    fn names_and_addresses() {
        for ok in ["a", "My_server-2", &"x".repeat(64)] {
            name(ok).unwrap();
        }
        for (bad, why) in [
            ("", "required"),
            ("a b", "invalid"),
            ("é", "invalid"),
            ("a:b", "invalid"),
            (&"x".repeat(65), "invalid"),
        ] {
            assert_eq!(problem(name(bad)), pair("name", why));
        }
        assert_eq!(
            address("  https://h.io/mcp?x=1 ").unwrap(),
            "https://h.io/mcp?x=1"
        );
        for ok in ["http://127.0.0.1:80/", "https://h.io/${TEAM}/mcp"] {
            assert_eq!(address(ok).unwrap(), ok);
        }
        for (bad, why) in [
            (" ", "required"),
            ("h.io/mcp", "invalid"),
            ("http:h.io", "invalid"),
            ("ftp://h.io", "invalid"),
            ("file:///etc/passwd", "invalid"),
            ("https://", "invalid"),
            ("https://canary@h.io", "invalid"),
            ("https://u:canary@h.io", "invalid"),
            ("https://h.io/a b", "invalid"),
            ("https://h.io/\ncanary", "invalid"),
            ("https://h.io/?k=••••", "masked"),
        ] {
            assert_eq!(problem(address(bad)), pair("url", why), "{bad}");
        }
    }

    #[test]
    fn a_definition_becomes_an_entry() {
        let http = define(
            json!({ "transport": "http", "url": "https://h.io/mcp", "headers": [
            { "name": "X-Key", "value": { "kind": "secret", "value": "v1" } },
            { "name": "Authorization", "value": { "kind": "variable", "variable": "TOKEN" } },
        ], "oauth": { "clientId": " id ", "callbackPort": 8080, "clientSecret": "canary" } }),
        );
        let built = build(&http, McpScope::Local).unwrap();
        assert_eq!(
            built,
            json!({
                "type": "http", "url": "https://h.io/mcp",
                "headers": { "X-Key": "v1", "Authorization": "${TOKEN}" },
                "oauth": { "clientId": "id", "callbackPort": 8080 },
            })
        );
        let stdio = define(
            json!({ "transport": "stdio", "command": r#""C:\Program Files\s.exe" -d D:\x\ 'a b'"#,
            "env": [{ "name": "K", "value": { "kind": "plain", "value": "" } }] }),
        );
        assert_eq!(
            build(&stdio, McpScope::Project).unwrap(),
            json!({
                "type": "stdio", "command": r"C:\Program Files\s.exe", "args": ["-d", r"D:\x\", "a b"], "env": { "K": "" },
            })
        );
        for (command, why) in [
            ("", "required"),
            ("\"\" x", "required"),
            ("a 'b", "invalid"),
            ("a --t ••••", "masked"),
        ] {
            let stdio = define(json!({ "transport": "stdio", "command": command, "env": [] }));
            assert_eq!(
                problem(build(&stdio, McpScope::Local)),
                pair("command", why)
            );
        }
    }

    #[test]
    fn a_shared_file_takes_no_secret() {
        let http = |name: &str, value: Value| {
            define(
                json!({ "transport": "sse", "url": "https://h.io", "headers": [{ "name": name, "value": value }] }),
            )
        };
        let secret = json!({ "kind": "secret", "value": "canary" });
        let plain = json!({ "kind": "plain", "value": "canary" });
        for (name, value) in [
            ("X", &secret),
            ("authorization", &plain),
            ("Proxy-Authorization", &plain),
            ("COOKIE", &plain),
        ] {
            let d = http(name, value.clone());
            let refused = detail(build(&d, McpScope::Project).unwrap_err());
            assert_eq!(
                refused,
                json!({ "field": "headers", "problem": "secretInProject", "item": name })
            );
            build(&d, McpScope::Local).unwrap();
            build(&d, McpScope::User).unwrap();
        }
        build(&http("X", plain), McpScope::Project).unwrap();
        let env = define(
            json!({ "transport": "stdio", "command": "srv", "env": [{ "name": "K", "value": secret }] }),
        );
        assert_eq!(
            problem(build(&env, McpScope::Project)),
            pair("env", "secretInProject")
        );
    }

    #[test]
    fn a_secret_typed_in_the_address_or_the_command_is_not_shared_either() {
        for (key, value, secret) in [
            ("url", "https://h.io/mcp?project=abc&read_only=true", false),
            ("url", "https://h.io/mcp?api_key=canary", true),
            ("url", "https://h.io/mcp?api_key=${KEY}", false),
            (
                "url",
                "https://h.io/s/canary0123456789012345678901/mcp",
                true,
            ),
            (
                "url",
                "https://h.io/s/${A_LONG_VARIABLE_NAME_0123456}/mcp",
                false,
            ),
            ("command", "npx -y @scope/server --port 80 /srv/data", false),
            ("command", "srv --token canary", true),
            ("command", "srv --token=canary", true),
            ("command", "srv --token ${TOKEN} --port 80", false),
            (
                "command",
                "npx mcp-remote https://h.io/mcp?x=1 --header \"Authorization: Bearer ${T}\"",
                false,
            ),
            (
                "command",
                "npx mcp-remote https://h.io --header \"Authorization: Bearer canary\"",
                true,
            ),
            ("command", "npx srv postgresql://u:canary@h/db", true),
            // A name that only looks like one is no reason to refuse.
            ("command", "srv --auth-mode oauth --keyspace main", false),
            ("command", "srv --max-tokens 4096 --author me", false),
            ("command", "srv --key-file=/etc/id.pem --no-auth", false),
            (
                "command",
                "npx mcp-server-postgres16-extended-edition",
                false,
            ),
            ("command", "srv --url=https://h.io/mcp?project=abc", false),
            (
                "command",
                "npx mcp-remote https://h.io/mcp?author=me",
                false,
            ),
            (
                "url",
                "https://h.io/mcp-server-for-the-2026-roadmap/mcp?author=me",
                false,
            ),
            ("command", "srv --apiKey canary", true),
            ("command", "srv --auth-token canary", true),
            ("command", "SECRET_KEY_BASE=canary srv", true),
            ("command", "sh -c \"API_KEY=canary srv\"", true),
            (
                "command",
                "srv --auth-mode sk-canary-0a1b2c3d4e5f6a7b8c9d",
                true,
            ),
            ("command", "srv 3f2b8c1e-9d4a-4c7b-8e6f-1a2b3c4d5e6f", true),
            ("command", "srv --url=https://u:canary@h.io", true),
            ("command", "srv --token https://h.io/canary", true),
            ("url", "https://h.io/mcp?accessToken=canary", true),
        ] {
            let d = if key == "url" {
                define(json!({ "transport": "http", "url": value, "headers": [] }))
            } else {
                define(json!({ "transport": "stdio", "command": value, "env": [] }))
            };
            assert_eq!(launch_has_secret(&d), secret, "{value}");
            build(&d, McpScope::Local).unwrap();
            let shared = build(&d, McpScope::Project);
            if secret {
                assert_eq!(problem(shared), pair(key, "secretInProject"), "{value}");
            } else {
                shared.unwrap();
            }
        }
    }

    #[test]
    fn header_and_variable_checks_name_the_culprit_but_never_a_value() {
        let build_with = |field: Value| {
            let d = json!({ "transport": "http", "url": "https://h.io", "headers": field });
            build(&define(d), McpScope::Local)
        };
        let secret = |name: &str, v: &str| json!({ "name": name, "value": { "kind": "secret", "value": v } });
        let refused = |fields: Value| detail(build_with(fields).unwrap_err());
        // Pasted whole in the name field: not quoted back.
        assert_eq!(
            refused(json!([secret("Authorization: Bearer canary", "x")])),
            json!({ "field": "headers", "problem": "invalid" })
        );
        assert_eq!(refused(json!([secret("X", " ")]))["problem"], "required");
        assert_eq!(
            refused(json!([secret("X", "a\r\nY: canary")]))["problem"],
            "invalid"
        );
        assert_eq!(
            refused(json!([secret("X", "a"), secret("x", "b")])),
            json!({ "field": "headers", "problem": "invalid", "item": "x" })
        );
        let odd = json!([{ "name": "X", "value": { "kind": "variable", "variable": "A}canary" } }]);
        assert_eq!(refused(odd)["problem"], "invalid");
        let keep = json!([{ "name": "X", "value": { "kind": "keep" } }]);
        assert_eq!(refused(keep)["problem"], "required");
    }

    #[test]
    fn an_edit_keeps_what_it_does_not_name() {
        let entry = json!({
            "headersHelper": "h.sh", "type": "http", "url": "https://h.io", "timeout": 5,
            "headers": { "X-Key": "canary", "Gone": "canary" }, "oauth": { "clientId": "canary", "scopes": "a b" },
        });
        let same = patched(&entry, &patch(json!({})), McpScope::User).unwrap();
        assert_eq!(same.to_string(), entry.to_string());

        let next = patched(&entry, &patch(json!({
            "headers": [{ "name": "New", "value": { "kind": "plain", "value": "n" } }, { "name": "x-key", "value": { "kind": "keep" } }],
            "oauth": { "callbackPort": 9000, "clientId": "" },
        })), McpScope::User).unwrap();
        assert_eq!(
            next,
            json!({
                "headersHelper": "h.sh", "type": "http", "url": "https://h.io", "timeout": 5,
                "headers": { "New": "n", "x-key": "canary" }, "oauth": { "clientId": "canary", "scopes": "a b", "callbackPort": 9000 },
            })
        );
        assert!(identity_changed(&entry, &next));
        // A port alone does not make Claude Code forget the sign-in.
        let port = patched(
            &entry,
            &patch(json!({ "oauth": { "callbackPort": 9000 } })),
            McpScope::User,
        )
        .unwrap();
        assert!(!identity_changed(&entry, &port));
        let none = patched(&entry, &patch(json!({ "headers": [] })), McpScope::User).unwrap();
        assert!(none.get("headers").is_none());
    }

    #[test]
    fn an_edit_of_the_wrong_kind_or_port_is_refused() {
        let http = json!({ "url": "https://h.io" });
        let stdio = json!({ "command": "srv", "args": ["a"], "cwd": "/x" });
        let refused = |entry: &Value, p: Value| problem(patched(entry, &patch(p), McpScope::User));
        assert_eq!(
            refused(&http, json!({ "command": "x" })),
            pair("command", "invalid")
        );
        assert_eq!(
            refused(&stdio, json!({ "url": "https://x.io" })),
            pair("url", "invalid")
        );
        assert_eq!(
            refused(&stdio, json!({ "oauth": { "clientId": "x" } })),
            pair("clientId", "invalid")
        );
        for port in [80, 1023, 65536] {
            assert_eq!(
                refused(&http, json!({ "oauth": { "callbackPort": port } })),
                pair("callbackPort", "invalid")
            );
        }
        assert_eq!(
            refused(&http, json!({ "oauth": { "clientSecret": "canary" } })),
            pair("clientId", "required")
        );
        let next = patched(
            &stdio,
            &patch(json!({ "command": "srv 'b c'" })),
            McpScope::User,
        )
        .unwrap();
        assert_eq!(
            next,
            json!({ "command": "srv", "args": ["b c"], "cwd": "/x" })
        );
    }

    #[test]
    fn a_stored_value_is_named_and_never_returned() {
        let config = json!({ "headers": { "A": "canary", "B": "${TOKEN}", "C": "Bearer ${T}", "D": "${T:-canary}" } });
        let shown = serde_json::to_value(stored(&config, "headers")).unwrap();
        assert_eq!(
            shown,
            json!([
                { "name": "A", "value": { "kind": "stored" } },
                { "name": "B", "value": { "kind": "variable", "variable": "TOKEN" } },
                { "name": "C", "value": { "kind": "stored" } },
                { "name": "D", "value": { "kind": "stored" } },
            ])
        );
    }
}
