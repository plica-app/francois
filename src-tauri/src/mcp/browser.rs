//! Opening the sign-in link from the core (FR-35, FR-59).
//!
//! The link comes from a third party through Claude Code. It is opened only if it is `https`, or
//! `http` to this machine, and never printed.

use super::Sensitive;
use url::{Host, Url};

/// The link as it may be opened, or `None`. What is returned is the parsed address written back, so
/// that the browser cannot read it otherwise than this check did.
pub fn allowed(link: &str) -> Option<Sensitive> {
    let url = Url::parse(link).ok()?;
    let host = url.host()?;
    let here = match host {
        Host::Domain(name) => name == "localhost",
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
    };
    let scheme = match url.scheme() {
        "https" => true,
        "http" => here,
        _ => false,
    };
    let anonymous = url.username().is_empty() && url.password().is_none();
    (scheme && anonymous).then(|| Sensitive::new(url.as_str()))
}

/// One argument to the system's opener, never a shell line: `cmd /c start` cuts it at `&`.
pub fn open(link: &str) -> std::io::Result<()> {
    crate::process_util::open_http_url(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_this_machine() {
        for link in [
            "https://auth.example.com/authorize?a=1&state=x&redirect_uri=http%3A%2F%2Flocalhost%3A1%2Fcallback",
            "http://localhost:8080/authorize",
            "http://127.0.0.1/a",
            "http://127.9.8.7:1/a",
            "http://[::1]:3000/a",
        ] {
            assert_eq!(allowed(link).unwrap().expose(), link);
        }
        for link in [
            "http://auth.example.com/authorize",
            "http://localhost.evil.com/",
            "http://127.0.0.1.evil.com/",
            "http://192.168.1.2/",
            "http://0.0.0.0/",
            "http://[::ffff:1.2.3.4]/",
            "https://user@example.com/",
            "https://user:pass@example.com/",
            "http://localhost@evil.com/",
            "http://:pw@localhost/",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "ms-settings:privacy",
            "ftp://localhost/",
            "\\\\evil\\share",
            "--help",
            "https://",
            "",
        ] {
            assert!(allowed(link).is_none(), "{link}");
        }
    }

    #[test]
    fn what_is_opened_is_what_was_checked() {
        let opened = |link: &str| allowed(link).unwrap().expose().to_string();
        assert_eq!(opened(" https://a.com/x\n"), "https://a.com/x");
        assert_eq!(opened("https:\\\\a.com\\x"), "https://a.com/x");
        assert_eq!(
            opened("https://a.com/?q=\" --x"),
            "https://a.com/?q=%22%20--x"
        );
    }
}
