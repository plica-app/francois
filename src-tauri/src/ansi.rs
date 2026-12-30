//! Terminal escapes, removed as whole sequences from text that a program or an agent wrote. A leaf:
//! `github` and `cohorte` both use it.

use regex::Regex;
use std::borrow::Cow;
use std::sync::OnceLock;

static ANSI: OnceLock<Regex> = OnceLock::new();

/// CSI (`ESC [`, or its one-byte form), the strings that run to BEL or ST (OSC, DCS, SOS, PM, APC),
/// then every other escape (`ESC 7`, `ESC ( B`).
fn ansi() -> &'static Regex {
    ANSI.get_or_init(|| {
        Regex::new(concat!(
            r"(?:\x1b\[|\x{9b})[0-?]*[ -/]*[@-~]",
            r"|\x1b[\]PX^_][^\x07\x1b]*(?:\x07|\x1b\\)",
            r"|\x1b[ -/]*[0-~]",
        ))
        .unwrap()
    })
}

/// `raw` without its escape sequences. The other control characters are the caller's.
pub(crate) fn strip(raw: &str) -> Cow<'_, str> {
    ansi().replace_all(raw, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_sequence_goes_and_the_text_around_it_stays() {
        for sequence in [
            "\x1b[31m",
            "\x1b[0;1;38;5;200m",
            "\x1b[?25l",
            "\x1b[>4;2m",
            "\x1b[2 q",
            "\x1b[3~",
            "\u{9b}31m",
            "\x1b]0;title\x07",
            "\x1b]8;;http://x\x1b\\",
            "\x1bPq#0\x1b\\",
            "\x1b7",
            "\x1b(B",
            "\x1bc",
            "\x1b=",
        ] {
            assert_eq!(strip(&format!("a{sequence}b")), "ab", "{sequence:?}");
        }
    }

    #[test]
    fn text_without_an_escape_is_left_alone() {
        let text = "[31m ]0; é\n\t";
        assert_eq!(strip(text), text);
    }
}
