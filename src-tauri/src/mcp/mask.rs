//! What may be shown of an address, a command line or a CLI error (FR-17).

use serde_json::Value;

pub const MASK: &str = "••••";
const NAMES: [&str; 6] = ["key", "token", "secret", "pass", "auth", "credential"];
const LONG: usize = 24;
const ERROR_CHARS: usize = 300;

/// Does a flag, variable or header name announce a secret?
pub fn is_secret_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    NAMES.iter().any(|n| name.contains(n))
}

fn is_long_mix(text: &str) -> bool {
    text.chars().count() >= LONG
        && text.chars().any(char::is_alphabetic)
        && text.chars().any(|c| c.is_ascii_digit())
}

/// Works on the text, not on a parsed URL: `${VAR}` has to survive, and an address nobody can parse
/// must be masked too.
pub fn address(url: &str) -> String {
    let (rest, fragment) = match url.split_once('#') {
        Some((rest, _)) => (rest, true),
        None => (url, false),
    };
    let (rest, query) = match rest.split_once('?') {
        Some((rest, query)) => (rest, Some(query)),
        None => (rest, None),
    };
    let (scheme, rest) = match rest.find("://") {
        Some(at) => rest.split_at(at + 3),
        None => ("", rest),
    };
    let (authority, path) = match rest.find(['/', '\\']) {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    let mut out = String::from(scheme);
    // `me:pa/ss@host`: the "port" is the start of a password.
    let port = authority.rsplit_once(':').map(|(_, port)| port);
    let split_password = path.contains('@')
        && port.is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()));
    let authority = if split_password { MASK } else { authority };
    // The last `@`: a password may hold one.
    match authority.rsplit_once('@') {
        Some((_, host)) => {
            out.push_str(MASK);
            out.push('@');
            out.push_str(host);
        }
        None => out.push_str(authority),
    }
    for (i, segment) in path.split('/').enumerate() {
        if i > 0 {
            out.push('/');
        }
        // The rest of such a password. `/@scope/package` is an ordinary path.
        if is_long_mix(segment) || segment.trim_start_matches('@').contains('@') {
            out.push_str(MASK);
        } else {
            out.push_str(segment);
        }
    }
    if let Some(query) = query {
        out.push('?');
        let pairs: Vec<String> = query
            .split('&')
            .map(|pair| match pair.split_once('=') {
                Some((name, _)) if !is_long_mix(name) => format!("{name}={MASK}"),
                _ => MASK.to_string(),
            })
            .collect();
        out.push_str(&pairs.join("&"));
    }
    if fragment {
        out.push('#');
        out.push_str(MASK);
    }
    out
}

/// The host of an address, for "Could not reach …". Never the user or the password.
pub fn host_of(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    // `${HOST}` is a name, not a host.
    let host = parsed.host_str().filter(|h| !h.contains('$'))?;
    Some(match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    })
}

fn bare(name: &str) -> &str {
    name.trim_matches(['"', '\'', '-', '{', '('])
}

/// A value that stands alone: an address, a long token, or something harmless.
fn value(text: &str) -> String {
    if text.contains("://") {
        address(text)
    } else if is_long_mix(text) && !text.contains(['/', '\\']) {
        MASK.to_string()
    } else {
        text.to_string()
    }
}

/// What the words read so far say about the next one.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    Plain,
    /// After `--token`: the next word is the value.
    Secret,
    /// After `--header`: the next word is `Name: value`.
    Header,
    /// After `Authorization:` or an opened quote: everything up to the end of the argument.
    Rest,
}

fn word(text: &str, after: Next) -> (String, Next) {
    match after {
        Next::Secret => return (MASK.to_string(), Next::Plain),
        Next::Rest => return (MASK.to_string(), Next::Rest),
        Next::Header => {
            return match text.split_once(':') {
                Some((name, "")) => (format!("{name}:"), Next::Rest),
                Some((name, _)) => (format!("{name}:{MASK}"), Next::Plain),
                None => (MASK.to_string(), Next::Plain),
            }
        }
        Next::Plain => {}
    }
    let joined = text
        .char_indices()
        .find(|(_, c)| matches!(c, '=' | ':'))
        .map(|(at, c)| (&text[..at], c, &text[at + 1..]));
    if let Some((name, sep, rest)) = joined {
        if is_secret_name(bare(name)) && !name.contains(['/', '\\']) {
            return match rest {
                "" => (text.to_string(), Next::Rest),
                _ if rest.starts_with(['"', '\'']) => (format!("{name}{sep}{MASK}"), Next::Rest),
                _ => (format!("{name}{sep}{MASK}"), Next::Plain),
            };
        }
        if sep == '=' {
            return (format!("{name}={}", value(rest)), Next::Plain);
        }
        return (value(text), Next::Plain);
    }
    let flag = text.trim_start_matches(['"', '\'']);
    if flag.starts_with('-') {
        let next = if matches!(flag, "-H" | "--header" | "--headers") {
            Next::Header
        } else if is_secret_name(flag) {
            Next::Secret
        } else {
            Next::Plain
        };
        return (text.to_string(), next);
    }
    (value(text), Next::Plain)
}

/// One argument. It may hold several words (`sh -c "API_KEY=… srv"`, `"Authorization: Bearer …"`).
fn argument(text: &str, after: Next) -> (String, Next) {
    if after == Next::Secret {
        return (MASK.to_string(), Next::Plain);
    }
    let mut state = after;
    let mut out = Vec::new();
    for part in text.split_whitespace() {
        let was_rest = state == Next::Rest;
        let (shown, next) = word(part, state);
        if !was_rest || out.last().map(String::as_str) != Some(MASK) {
            out.push(shown);
        }
        state = next;
    }
    // `Rest` ends with the argument; a trailing `--token` still speaks for the next one.
    let state = if state == Next::Rest {
        Next::Plain
    } else {
        state
    };
    (out.join(" "), state)
}

pub fn command_line(command: &str, args: &[&str]) -> String {
    let (program, mut state) = argument(command, Next::Plain);
    let mut out = vec![program];
    for arg in args {
        let (shown, next) = argument(arg, state);
        out.push(shown);
        state = next;
    }
    out.join(" ")
}

/// A stdio server known only from `mcp_status`, where `${VAR}` is already expanded.
pub fn program_only(command: &str) -> String {
    let first = command.split_whitespace().next().unwrap_or_default();
    let name = first.rsplit(['/', '\\']).next().unwrap_or_default();
    format!("{} …", value(name))
}

fn args_of(config: &Value) -> Vec<&str> {
    config
        .get("args")
        .and_then(Value::as_array)
        .map(|args| args.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// The launch line of an entry read from a config file, where `${VAR}` is not expanded.
pub fn launch_of(config: &Value) -> Option<String> {
    if let Some(url) = config.get("url").and_then(Value::as_str) {
        return Some(address(url));
    }
    let command = config.get("command").and_then(Value::as_str)?;
    Some(command_line(command, &args_of(config)))
}

/// Every value of these entries that must not come back in an error the CLI words. All of them at
/// once: one server's sentence may quote what belongs to another.
pub fn secrets_of<'a>(configs: impl Iterator<Item = &'a Value>) -> Vec<String> {
    let mut out: Vec<String> = configs.flat_map(entry_secrets).collect();
    // Shorter ones would cut ordinary words out of the sentence.
    out.retain(|s| s.chars().count() >= 4);
    // The longest first: a shorter one may be a part of it.
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out.dedup();
    out
}

fn entry_secrets(config: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in ["headers", "env"] {
        for v in config
            .get(key)
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|o| o.values())
            .filter_map(Value::as_str)
        {
            out.push(v.to_string());
            // `Bearer <token>`: the token alone too.
            out.extend(v.split_whitespace().skip(1).map(str::to_string));
        }
    }
    if let Some(oauth) = config.get("oauth").and_then(Value::as_object) {
        out.extend(oauth.values().filter_map(Value::as_str).map(String::from));
    }
    // An argument the launch line would mask.
    let command = config
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut state = argument(command, Next::Plain).1;
    for arg in args_of(config) {
        let (shown, next) = argument(arg, state);
        if shown != arg {
            out.push(arg.to_string());
            if let Some((_, v)) = arg.split_once(['=', ':']) {
                out.push(v.trim().to_string());
            }
            out.extend(arg.split_whitespace().skip(1).map(str::to_string));
        }
        state = next;
    }
    out
}

/// FR-14: the CLI's own sentence as one line of plain text, without any of `secrets`.
pub fn error_text(text: &str, secrets: &[String]) -> Option<String> {
    let mut text = text.to_string();
    for secret in secrets {
        text = text.replace(secret, MASK);
    }
    let plain: String = text
        .chars()
        .map(|c| {
            if c.is_control() || crate::ipc::is_bidi_control(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut state = Next::Plain;
    let mut words = Vec::new();
    for part in plain.split_whitespace() {
        // Prose is not a command line: "Authorization: …" hides its value, "the key was" does not.
        let (shown, next) = word(part, state);
        words.push(shown);
        state = match next {
            Next::Rest if state != Next::Rest => Next::Rest,
            Next::Secret | Next::Header => next,
            Next::Rest => Next::Rest,
            Next::Plain => Next::Plain,
        };
    }
    words.dedup_by(|a, b| a == MASK && b == MASK);
    let line: String = words.join(" ").chars().take(ERROR_CHARS).collect();
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LONG_TOKEN: &str = "abcdefghijkl0123456789mnop";

    #[test]
    fn an_address_keeps_its_host_and_its_short_path_only() {
        for (url, shown) in [
            (
                "https://mcp.linear.app/mcp",
                "https://mcp.linear.app/mcp".to_string(),
            ),
            (
                "https://me:pw@host.io/mcp",
                format!("https://{MASK}@host.io/mcp"),
            ),
            (
                "https://me:p@w@host.io/mcp",
                format!("https://{MASK}@host.io/mcp"),
            ),
            (
                "https://h.io/x?team=a&k=v#frag",
                format!("https://h.io/x?team={MASK}&k={MASK}#{MASK}"),
            ),
            ("https://h.io/x?bare", format!("https://h.io/x?{MASK}")),
            (
                "https://${HOST}/v1/${TOKEN}",
                "https://${HOST}/v1/${TOKEN}".to_string(),
            ),
        ] {
            assert_eq!(address(url), shown);
        }
        assert_eq!(
            address(&format!("https://h.io/s/{LONG_TOKEN}/mcp")),
            format!("https://h.io/s/{MASK}/mcp")
        );
        // No scheme, or a password a lenient parser would accept: still nothing in clear.
        assert!(!address("h.io/x?key=canary").contains("canary"));
        for url in ["https://me:can/ary@h.io", "https://me:12/can/ary@h.io"] {
            let shown = address(url);
            assert!(
                !shown.contains("ary") && !shown.contains("me:can"),
                "{shown}"
            );
        }
        let scoped = "https://h.io:8080/@scope/pkg";
        assert_eq!(address(scoped), scoped);
    }

    #[test]
    fn a_command_line_masks_what_a_flag_or_a_variable_announces() {
        for (args, shown) in [
            (
                vec!["-y", "srv", "--port", "80"],
                "npx -y srv --port 80".to_string(),
            ),
            (vec!["--api-key", "canary"], format!("npx --api-key {MASK}")),
            (vec!["--TOKEN=canary"], format!("npx --TOKEN={MASK}")),
            (
                vec!["API_KEY=canary", "srv"],
                format!("npx API_KEY={MASK} srv"),
            ),
            (
                vec!["--header", "Authorization: Bearer canary"],
                format!("npx --header Authorization: {MASK}"),
            ),
            (
                vec!["--header", "X-Team:canary"],
                format!("npx --header X-Team:{MASK}"),
            ),
            (
                vec!["Authorization: Bearer canary"],
                format!("npx Authorization: {MASK}"),
            ),
            (
                vec!["-c", "API_KEY='can ary' srv"],
                format!("npx -c API_KEY={MASK} {MASK}"),
            ),
            (
                vec!["postgres://u:canary@db/x"],
                format!("npx postgres://{MASK}@db/x"),
            ),
            (
                vec!["--url=https://h.io/?t=canary"],
                format!("npx --url=https://h.io/?t={MASK}"),
            ),
            (vec![LONG_TOKEN], format!("npx {MASK}")),
            (
                vec!["C:\\tools\\srv1\\abcdefghijkl.exe"],
                "npx C:\\tools\\srv1\\abcdefghijkl.exe".into(),
            ),
        ] {
            let line = command_line("npx", &args);
            assert_eq!(line, shown);
            assert!(!line.contains("canary"));
        }
    }

    #[test]
    fn a_line_known_from_the_cli_is_the_program_name_alone() {
        assert_eq!(program_only("/usr/local/bin/node"), "node …");
        assert_eq!(program_only("C:\\bin\\srv.exe"), "srv.exe …");
        assert_eq!(program_only("npx --token a/canary"), "npx …");
    }

    #[test]
    fn a_host_never_holds_the_credentials() {
        assert_eq!(
            host_of("https://u:p@h.io:8443/x").as_deref(),
            Some("h.io:8443")
        );
        assert_eq!(host_of("https://${HOST}/x"), None);
    }

    #[test]
    fn an_error_is_one_short_plain_line_without_the_entrys_values() {
        let config = json!({
            "headers": { "X-Team": "canary-header", "Authorization": "Bearer canary-bearer" },
            "env": { "A": "canary-env" },
            "oauth": { "clientId": "canary-client" },
            "command": "srv",
            "args": ["--token", "canary-arg", "--api-key=canary-joined"],
        });
        let raw = "bad canary-header,\ncanary-bearer canary-env (canary-client) canary-arg \
                   canary-joined at https://h.io/cb?code=canary\u{202e} <b>x</b>";
        let line = error_text(raw, &secrets_of([&config].into_iter())).unwrap();
        assert!(!line.contains("canary"), "{line}");
        assert!(!line.contains('\n') && !line.contains('\u{202e}'));
        assert!(line.contains("https://h.io/cb?code=") && line.contains("<b>x</b>"));

        assert_eq!(
            error_text("x ".repeat(400).as_str(), &[])
                .unwrap()
                .chars()
                .count(),
            300
        );
        assert_eq!(error_text(" \n", &[]), None);
        assert_eq!(
            error_text("connection refused by the key server", &[]).as_deref(),
            Some("connection refused by the key server")
        );
    }
}
