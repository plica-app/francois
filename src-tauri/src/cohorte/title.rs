//! FR-5 of show-under-running-only-what-cohorte-is-working: a title without its Markdown marks.
//! The rules are those of Cohorte's own screen. Only marks with a partner go; the rest stays.

use super::lane::sanitize;

const MAX_TITLE: usize = 200;
/// What is read of a title, before its marks are taken out.
const MAX_READ: usize = 2_000;
/// Marks inside marks; deeper ones stay as written.
const MAX_DEPTH: u8 = 8;
/// What a backslash keeps alone.
const ESCAPED: [char; 7] = ['*', '_', '`', '[', ']', '|', '#'];

/// `text` as a title shows it: controls out, then the marks, then the cut. Empty when nothing is
/// left.
pub(super) fn plain(text: &str) -> String {
    let read: Vec<char> = sanitize(text, MAX_READ).chars().collect();
    let mut shown = String::new();
    render(&read, 0, &mut shown);
    let cut: String = shown.chars().take(MAX_TITLE).collect();
    cut.trim().to_string()
}

/// A stretch no mark is looked for inside, ending before `end`.
#[derive(Clone, Copy)]
struct Span {
    end: usize,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Escape,
    /// Code between two runs of this many backquotes.
    Code(usize),
    Address,
    /// Backquotes with no partner.
    Literal,
}

struct Link {
    /// The label's `[` and `]`, and the `)` that ends the address.
    open: usize,
    close: usize,
    end: usize,
}

/// One text and what is found in it once, so that no search is repeated.
struct Scan<'a> {
    text: &'a [char],
    spans: Vec<Option<Span>>,
    /// The `]` or `)` that closes the `[` or `(` at this place.
    pair: Vec<Option<usize>>,
}

/// How many times the character at `at` repeats from there.
fn run_of(text: &[char], at: usize) -> usize {
    text[at..].iter().take_while(|c| **c == text[at]).count()
}

/// Where the run of exactly `length` backquotes that closes the code starts.
fn closing_run(text: &[char], from: usize, length: usize) -> Option<usize> {
    let mut at = from;
    while at < text.len() {
        if text[at] != '`' {
            at += 1;
            continue;
        }
        let run = run_of(text, at);
        if run == length {
            return Some(at);
        }
        at += run;
    }
    None
}

fn address(text: &[char], at: usize) -> Option<Span> {
    let rest = &text[at + 1..];
    let starts =
        |scheme: &str| rest.len() >= scheme.len() && scheme.chars().zip(rest).all(|(a, &b)| a == b);
    if !starts("https://") && !starts("http://") {
        return None;
    }
    let stop = rest
        .iter()
        .position(|c| c.is_whitespace() || matches!(c, '<' | '>'))?;
    (rest[stop] == '>').then_some(Span {
        end: at + stop + 2,
        kind: Kind::Address,
    })
}

impl<'a> Scan<'a> {
    fn new(text: &'a [char]) -> Self {
        let mut spans: Vec<Option<Span>> = vec![None; text.len()];
        let mut pair = vec![None; text.len()];
        let (mut brackets, mut parens) = (Vec::new(), Vec::new());
        let mut at = 0;
        while at < text.len() {
            let span = match text[at] {
                '\\' if text.get(at + 1).is_some_and(|c| ESCAPED.contains(c)) => Some(Span {
                    end: at + 2,
                    kind: Kind::Escape,
                }),
                '`' => {
                    let run = run_of(text, at);
                    Some(match closing_run(text, at + run, run) {
                        Some(close) => Span {
                            end: close + run,
                            kind: Kind::Code(run),
                        },
                        None => Span {
                            end: at + run,
                            kind: Kind::Literal,
                        },
                    })
                }
                '<' => address(text, at),
                _ => None,
            };
            if let Some(span) = span {
                spans[at] = Some(span);
                at = span.end;
                continue;
            }
            match text[at] {
                '[' => brackets.push(at),
                '(' => parens.push(at),
                ']' => {
                    if let Some(open) = brackets.pop() {
                        pair[open] = Some(at);
                    }
                }
                ')' => {
                    if let Some(open) = parens.pop() {
                        pair[open] = Some(at);
                    }
                }
                _ => {}
            }
            at += 1;
        }
        Scan { text, spans, pair }
    }

    /// `[label](url)` or `![label](url)` starting at `at`, both parts written.
    fn link(&self, at: usize) -> Option<Link> {
        let open = match (self.text[at], self.text.get(at + 1)) {
            ('[', _) => at,
            ('!', Some('[')) => at + 1,
            _ => return None,
        };
        let close = self.pair[open]?;
        if self.text.get(close + 1) != Some(&'(') {
            return None;
        }
        let end = self.pair[close + 1]?;
        (close > open + 1 && end > close + 2).then_some(Link { open, close, end })
    }

    /// `length` marks at `at` can open: nothing of a word on their outer side, no space inside.
    fn opens(&self, at: usize, length: usize) -> bool {
        let mark = self.text[at];
        let before = at.checked_sub(1).map(|i| self.text[i]);
        let after = self.text.get(at + length).copied();
        !before.is_some_and(joins)
            && after.is_some_and(|c| !c.is_whitespace())
            // A single mark is not part of a longer run.
            && (length == 2 || (before != Some(mark) && after != Some(mark)))
    }

    /// The same, closing.
    fn closes(&self, at: usize, mark: char, length: usize) -> bool {
        if self
            .text
            .get(at..at + length)
            .is_none_or(|run| run.iter().any(|c| *c != mark))
        {
            return false;
        }
        let before = self.text[at - 1];
        let after = self.text.get(at + length).copied();
        !before.is_whitespace()
            && !after.is_some_and(joins)
            && (length == 2 || (before != mark && after != Some(mark)))
    }

    /// The first partner of the marks at `open`, never one inside code, an escape or a link.
    fn partner(&self, open: usize, length: usize) -> Option<usize> {
        let mark = self.text[open];
        let mut at = open + length;
        while at < self.text.len() {
            if let Some(span) = self.spans[at] {
                at = span.end;
            } else if let Some(link) = self.link(at) {
                at = link.end + 1;
            } else if at > open + length && self.closes(at, mark, length) {
                return Some(at);
            } else {
                at += 1;
            }
        }
        None
    }
}

/// On the outer side of a mark, these make it part of a word or of a path.
fn joins(c: char) -> bool {
    c.is_alphanumeric() || c == '/' || c == '*'
}

fn render(text: &[char], depth: u8, shown: &mut String) {
    if depth > MAX_DEPTH {
        shown.extend(text);
        return;
    }
    let scan = Scan::new(text);
    let mut at = 0;
    while at < text.len() {
        if let Some(Span { end, kind }) = scan.spans[at] {
            let kept = match kind {
                Kind::Escape => at + 1..end,
                Kind::Code(run) => at + run..end - run,
                Kind::Address => at + 1..end - 1,
                Kind::Literal => at..end,
            };
            shown.extend(&text[kept]);
            at = end;
            continue;
        }
        if let Some(Link { open, close, end }) = scan.link(at) {
            let mut label = String::new();
            render(&text[open + 1..close], depth + 1, &mut label);
            let url: String = text[close + 2..end].iter().collect();
            let written: String = text[open + 1..close].iter().collect();
            shown.push_str(&label);
            if label != url && written != url {
                shown.push_str(" (");
                shown.push_str(&url);
                shown.push(')');
            }
            at = end + 1;
            continue;
        }
        let mark = text[at];
        if mark == '*' || mark == '_' {
            let length = if mark == '*' && text.get(at + 1) == Some(&'*') {
                2
            } else {
                1
            };
            if scan.opens(at, length) {
                if let Some(close) = scan.partner(at, length) {
                    render(&text[at + length..close], depth + 1, shown);
                    at = close + length;
                    continue;
                }
            }
        }
        shown.push(mark);
        at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn shows(written: &str, shown: &str) {
        assert_eq!(plain(written), shown, "{written}");
    }

    #[track_caller]
    fn left(text: &str) {
        shows(text, text);
    }

    #[test]
    fn code_is_shown_exactly_as_written() {
        shows("a `code` b", "a code b");
        shows("``a ` b``", "a ` b");
        shows("`**bold** _x_ [a](b) \\*`", "**bold** _x_ [a](b) \\*");
        shows(
            "CLI: `francois sessions --parent <id>` always returns an empty list",
            "CLI: francois sessions --parent <id> always returns an empty list",
        );
    }

    #[test]
    fn bold_and_italics_lose_their_marks() {
        shows("**bold**", "bold");
        shows("**a _b_ `c`** d", "a b c d");
        shows("***both***", "both");
        shows("*word*, _word_.", "word, word.");
        shows("(_two words_)", "(two words)");
        shows("_snake_case_", "snake_case");
        shows("*a **b** c*", "a b c");
        shows("**a `**` b**", "a ** b");
        shows("*été*", "été");
    }

    #[test]
    fn links_keep_their_address() {
        shows(
            "see [the doc](https://a.io/x)",
            "see the doc (https://a.io/x)",
        );
        shows("![a **shot**](s.png)", "a shot (s.png)");
        shows("[https://a.io](https://a.io)", "https://a.io");
        shows("[w](https://a.io/b_(c))", "w (https://a.io/b_(c))");
        shows("<https://a.io/x_y>", "https://a.io/x_y");
        shows("**[a](b)**", "a (b)");
    }

    #[test]
    fn a_backslash_keeps_the_character_it_escapes() {
        for c in ['*', '_', '`', '[', ']', '|', '#'] {
            shows(&format!("a \\{c} b"), &format!("a {c} b"));
        }
        shows("\\*not italic\\*", "*not italic*");
        left("C:\\temp \\n");
    }

    #[test]
    fn everything_else_is_left_as_it_is() {
        for text in [
            "**/*.ts",
            "**/*.ts, **/*.rs",
            "src/**/*.ts and **/*.rs",
            "*.ts and *.rs",
            "2 * 3 * 4",
            "snake_case_name",
            "__init__",
            "<id>",
            "<https:// not one>",
            "#12",
            "a*b*c",
            "** spaced **",
            "**open",
            "open**",
            "one ` backquote",
            "``two` one",
            "_start",
            "[label] (url)",
            "[label]",
            "[](url)",
            "[label]()",
            "****",
        ] {
            left(text);
        }
    }

    #[test]
    fn controls_go_first_and_the_cut_comes_last() {
        shows("**a\u{1b}\u{202e}\nb**\u{0}", "a b");
        // The mark straddles the 200th character: it goes whole, then the text is cut.
        let written = format!("{} **bold** end", "x".repeat(196));
        shows(&written, &format!("{} bol", "x".repeat(196)));
        shows(&format!("**{}**", "y".repeat(400)), &"y".repeat(200));
        shows("`  `", "");
    }

    #[test]
    fn a_hostile_long_title_stays_bounded() {
        let started = std::time::Instant::now();
        for unit in [
            "[", "]", "](", "[a](", "[[a](b)", "**a ", "*a ", "_a ", "` ", "`", "<", "\\", "![",
            "(*", "[**",
        ] {
            let title = plain(&unit.repeat(100_000));
            assert!(title.chars().count() <= 200, "{unit}");
        }
        let nested = format!("{}x{}", "[".repeat(900), "](u)".repeat(270));
        assert!(plain(&nested).chars().count() <= 200);
        assert!(started.elapsed() < std::time::Duration::from_secs(30));
    }
}
