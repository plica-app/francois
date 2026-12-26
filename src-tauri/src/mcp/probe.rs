//! Asking an address whether it wants a sign-in (FR-53): one MCP `initialize`, with no header the user
//! typed, no redirect followed, 5 s. Only the status is read, never the body.

use super::app::resolve;
use super::edit::{address, answer};
use super::{McpProbeAddressInput, McpProbeAddressResult, McpProbeSignIn};
use crate::ipc::{blocking, AppError, IpcResult};
use serde_json::json;
use std::time::Duration;
use tauri::AppHandle;

const TIMEOUT: Duration = Duration::from_secs(5);

/// francois:mcp:probeAddress
#[tauri::command]
pub async fn mcp_probe_address(
    app: AppHandle,
    input: McpProbeAddressInput,
) -> IpcResult<McpProbeAddressResult> {
    blocking(move || {
        answer(resolve(&app, &input.target).and_then(|(_, context)| {
            let sign_in = probe(input.url.expose(), context.spec.runtime == "wsl")?;
            Ok(McpProbeAddressResult { sign_in })
        }))
    })
    .await
}

fn is_this_machine(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// May it be asked at all? In a distro, "this machine" is another one.
fn may_ask(url: &str, wsl: bool) -> bool {
    // `${VAR}` is Claude Code's to replace.
    if url.contains("${") {
        return false;
    }
    url::Url::parse(url).is_ok_and(|url| match is_this_machine(&url) {
        true => !wsl,
        false => url.scheme() == "https",
    })
}

pub fn probe(url: &str, wsl: bool) -> Result<McpProbeSignIn, AppError> {
    let url = address(url)?;
    if !may_ask(&url, wsl) {
        return Ok(McpProbeSignIn::Unknown);
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(TIMEOUT)
        .timeout(TIMEOUT)
        .redirects(0)
        .user_agent("francois")
        .build();
    let sent = agent
        .post(&url)
        .set("Accept", "application/json, text/event-stream")
        .send_json(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "francois", "version": env!("CARGO_PKG_VERSION") },
            },
        }));
    // The error is not kept: it quotes the address.
    Ok(match sent {
        Err(ureq::Error::Status(401, _)) => McpProbeSignIn::Required,
        Ok(answer) if (200..300).contains(&answer.status()) => McpProbeSignIn::NotRequired,
        _ => McpProbeSignIn::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Answers one request, and gives back what it was sent.
    fn server(head: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let seen = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut text = String::new();
            let mut buffer = [0; 4096];
            while !text.contains("clientInfo") {
                match stream.read(&mut buffer) {
                    Ok(n) if n > 0 => text.push_str(&String::from_utf8_lossy(&buffer[..n])),
                    _ => break,
                }
            }
            // The body never comes: it must not be waited for.
            let _ = stream.write_all(format!("HTTP/1.1 {head}\r\n\r\n").as_bytes());
            text
        });
        (url, seen)
    }

    #[test]
    fn the_status_of_one_request_decides() {
        for (head, expected) in [
            (
                "401 Unauthorized\r\nWWW-Authenticate: Bearer\r\nContent-Length: 0",
                McpProbeSignIn::Required,
            ),
            (
                "200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: 999999",
                McpProbeSignIn::NotRequired,
            ),
            (
                "302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0",
                McpProbeSignIn::Unknown,
            ),
            ("500 No\r\nContent-Length: 0", McpProbeSignIn::Unknown),
        ] {
            let (url, seen) = server(head);
            assert_eq!(probe(&url, false).unwrap(), expected, "{head}");
            let request = seen.join().unwrap();
            assert!(request.starts_with("POST /mcp "));
            assert!(request.contains("\"initialize\""));
            assert!(!request.to_ascii_lowercase().contains("authorization"));
        }
    }

    #[test]
    fn only_https_or_this_machine_is_asked() {
        for (url, wsl, ask) in [
            ("https://h.io/mcp", false, true),
            ("https://h.io/mcp", true, true),
            ("http://h.io/mcp", false, false),
            ("http://192.168.1.2/", false, false),
            ("http://localhost.evil.io/", false, false),
            ("http://localhost:3000/", false, true),
            ("http://127.8.0.1/", false, true),
            ("http://[::1]:80/", false, true),
            ("http://localhost:3000/", true, false),
            ("https://127.0.0.1/", true, false),
            ("https://h.io/${TOKEN}", false, false),
        ] {
            assert_eq!(may_ask(url, wsl), ask, "{url}");
        }
        assert_eq!(
            probe("http://h.io", false).unwrap(),
            McpProbeSignIn::Unknown
        );
        let error = probe("https://u:canary@h.io", false).unwrap_err();
        assert!(!format!("{error:?}").contains("canary"));
    }

    #[test]
    fn nobody_there_is_unknown() {
        let port = {
            let gone = TcpListener::bind("127.0.0.1:0").unwrap();
            gone.local_addr().unwrap().port()
        };
        let url = format!("http://127.0.0.1:{port}/");
        assert_eq!(probe(&url, false).unwrap(), McpProbeSignIn::Unknown);
    }
}
