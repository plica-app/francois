//! The one reader of one-line texts (titles, reasons, notes): the plain string without its
//! Markdown marks, and how each piece of it was written, from a single pass.
//! The rules are those of Cohorte's own screen. Only marks with a partner go; the rest stays.

use super::lane::sanitize_lines;
use serde::Serialize;

/// What is read of a text, before its marks are taken out.
const MAX_READ: usize = 2_000;
/// Marks inside marks; deeper ones stay as written.
const MAX_DEPTH: u8 = 8;
/// What a backslash keeps alone.
const ESCAPED: [char; 7] = ['*', '_', '`', '[', ']', '|', '#'];

/// The contract's `CohorteTextPart`.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct CohorteTextPart {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub code: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub strong: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub em: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    code: bool,
    strong: bool,
    em: bool,
}

/// The characters that are shown, each with how it is written.
type Shown = Vec<(char, Style)>;

/// A one-line text as read.
pub(super) struct Line {
    pub(super) plain: String,
    /// `None` when nothing is styled: `plain` is then the whole truth.
    pub(super) parts: Option<Vec<CohorteTextPart>>,
    /// Something was left out for length.
    pub(super) cut: bool,
}

/// `text` as one line shows it: controls out, the marks that start a line, the lines joined, the
/// inline marks, then the cut at `max` characters. `plain` is empty when nothing is left.
pub(super) fn line(text: &str, max: usize) -> Line {
    // Line breaks stay until the marks that start a line are gone.
    let kept = sanitize_lines(&text.replace('\r', "\n"), usize::MAX);
    let joined = kept.split('\n').map(unmarked).collect::<Vec<_>>().join(" ");
    let mut left = joined.chars();
    let read: Vec<char> = left.by_ref().take(MAX_READ).collect();
    let mut shown = Shown::new();
    render(&read, 0, Style::default(), &mut shown);

    let cut = left.next().is_some() || shown.len() > max;
    shown.truncate(max);
    let blank = |c: &(char, Style)| c.0.is_whitespace();
    let start = shown.iter().position(|c| !blank(c)).unwrap_or(shown.len());
    let end = shown
        .iter()
        .rposition(|c| !blank(c))
        .map_or(start, |i| i + 1);
    let shown = &shown[start..end];

    let styled = shown.iter().any(|c| c.1 != Style::default());
    Line {
        plain: shown.iter().map(|c| c.0).collect(),
        parts: styled.then(|| parts(shown)),
        cut,
    }
}

/// Neighbours with the same style are one part.
fn parts(shown: &[(char, Style)]) -> Vec<CohorteTextPart> {
    shown
        .chunk_by(|a, b| a.1 == b.1)
        .map(|run| {
            let Style { code, strong, em } = run[0].1;
            CohorteTextPart {
                text: run.iter().map(|c| c.0).collect(),
                code,
                strong,
                em,
            }
        })
        .collect()
}

/// A line without the marks that start it: headings, quotes, bullets.
fn unmarked(line: &str) -> &str {
    let mut shown = line;
    loop {
        let at = shown.trim_start_matches(' ');
        let hashes = at.len() - at.trim_start_matches('#').len();
        let rest = if (1..=6).contains(&hashes) {
            at[hashes..].strip_prefix(' ')
        } else {
            at.strip_prefix('>').or_else(|| {
                at.strip_prefix(['-', '*', '+'])
                    .and_then(|r| r.strip_prefix(' '))
            })
        };
        match rest {
            Some(rest) => shown = rest.trim_start_matches(' '),
            None => return shown,
        }
    }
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

fn push(shown: &mut Shown, text: &[char], style: Style) {
    shown.extend(text.iter().map(|&c| (c, style)));
}

fn render(text: &[char], depth: u8, style: Style, shown: &mut Shown) {
    if depth > MAX_DEPTH {
        push(shown, text, style);
        return;
    }
    let scan = Scan::new(text);
    let mut at = 0;
    while at < text.len() {
        if let Some(Span { end, kind }) = scan.spans[at] {
            let (kept, style) = match kind {
                Kind::Escape => (at + 1..end, style),
                Kind::Code(run) => (
                    at + run..end - run,
                    Style {
                        code: true,
                        ..style
                    },
                ),
                Kind::Address => (at + 1..end - 1, style),
                Kind::Literal => (at..end, style),
            };
            push(shown, &text[kept], style);
            at = end;
            continue;
        }
        if let Some(Link { open, close, end }) = scan.link(at) {
            let mut label = Shown::new();
            render(&text[open + 1..close], depth + 1, style, &mut label);
            let url = &text[close + 2..end];
            let written = &text[open + 1..close];
            let is_url = written == url || label.iter().map(|c| &c.0).eq(url);
            shown.append(&mut label);
            if !is_url {
                push(shown, &[' ', '('], style);
                push(shown, url, style);
                push(shown, &[')'], style);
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
                    let inner = if length == 2 {
                        Style {
                            strong: true,
                            ..style
                        }
                    } else {
                        Style { em: true, ..style }
                    };
                    render(&text[at + length..close], depth + 1, inner, shown);
                    at = close + length;
                    continue;
                }
            }
        }
        shown.push((mark, style));
        at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title `text` gives, after checking that its parts say the same as the plain string.
    #[track_caller]
    fn title(text: &str) -> Line {
        let title = line(text, 200);
        if let Some(parts) = &title.parts {
            let joined: String = parts.iter().map(|p| p.text.as_str()).collect();
            assert_eq!(joined, title.plain, "{text}");
            assert!(parts.iter().all(|p| !p.text.is_empty()), "{text}");
            assert!(parts.iter().any(|p| p.code || p.strong || p.em), "{text}");
            let style = |p: &CohorteTextPart| (p.code, p.strong, p.em);
            assert!(
                parts.windows(2).all(|two| style(&two[0]) != style(&two[1])),
                "{text}"
            );
        }
        title
    }

    #[track_caller]
    fn shows(written: &str, shown: &str) {
        assert_eq!(title(written).plain, shown, "{written}");
    }

    /// The parts of `text` as `(text, styles)`, the styles spelled `c`, `s`, `e`.
    fn parts(text: &str) -> Vec<(String, String)> {
        let styles = |p: &CohorteTextPart| {
            [(p.code, 'c'), (p.strong, 's'), (p.em, 'e')]
                .into_iter()
                .filter_map(|(on, letter)| on.then_some(letter))
                .collect()
        };
        title(text)
            .parts
            .unwrap_or_default()
            .iter()
            .map(|p| (p.text.clone(), styles(p)))
            .collect()
    }

    fn of(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter()
            .map(|(text, styles)| (text.to_string(), styles.to_string()))
            .collect()
    }

    #[test]
    fn parts_say_how_each_piece_is_written_and_styles_nest() {
        assert_eq!(
            parts("a `code` b"),
            of(&[("a ", ""), ("code", "c"), (" b", "")])
        );
        assert_eq!(parts("**a _b_**"), of(&[("a ", "s"), ("b", "se")]));
        assert_eq!(parts("***both***"), of(&[("both", "se")]));
        assert_eq!(parts("*word*"), of(&[("word", "e")]));
        assert_eq!(parts("**`x`** y"), of(&[("x", "cs"), (" y", "")]));
        // Neighbours with the same style are one part.
        assert_eq!(parts("`a``b` `c` `d`")[0], of(&[("a``b", "c")])[0]);
        assert_eq!(parts("**a** **b**").len(), 3);
        assert_eq!(parts("_a_\\*"), of(&[("a", "e"), ("*", "")]));
        assert_eq!(
            parts("[**a**](u)"),
            of(&[("a", "s"), (" (u)", "")]),
            "a link is its label, then its address"
        );
    }

    #[test]
    fn a_text_with_nothing_styled_has_no_parts() {
        for text in [
            "plain",
            "",
            "2 * 3 * 4",
            "[a](https://a.io)",
            "# Heading",
            "`  `",
        ] {
            assert_eq!(title(text).parts, None, "{text}");
        }
    }

    #[test]
    fn marks_at_the_start_of_a_line_go_before_the_lines_are_joined() {
        for (written, shown) in [
            ("# a", "a"),
            ("###### a", "a"),
            ("> a", "a"),
            (">a", "a"),
            ("- a", "a"),
            ("* a", "a"),
            ("+ a", "a"),
            ("> - ## a", "a"),
            ("## Why\n- one\n  - two\r\n> three", "Why one two  three"),
            ("x\r- y", "x y"),
            ("\u{1b}- a", "a"),
        ] {
            shows(written, shown);
        }
        for text in [
            "####### a",
            "#12",
            "-1",
            "*.ts",
            "2. x",
            "a - b",
            "a # b",
            "+1",
        ] {
            left(text);
        }
        assert_eq!(parts("- **a**"), of(&[("a", "s")]));
    }

    #[test]
    fn the_cut_comes_last_and_the_parts_are_cut_with_it() {
        let written = format!("{} **bold** end", "x".repeat(196));
        assert_eq!(
            parts(&written),
            of(&[(&format!("{} ", "x".repeat(196)), ""), ("bol", "s")])
        );
        // What the cut leaves at the end is trimmed from the parts too.
        let written = format!("**{}** `z`", "y".repeat(199));
        assert_eq!(parts(&written), of(&[(&"y".repeat(199), "s")]));
        // Another limit, and whether something was left out.
        assert_eq!(line("abcdef", 3).plain, "abc");
        assert!(line("abcd", 3).cut);
        assert!(!line("**abc**", 3).cut);
        assert!(line(&"`".repeat(2_001), 3_000).cut, "past what is read");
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
            let shown = title(&unit.repeat(100_000)).plain;
            assert!(shown.chars().count() <= 200, "{unit}");
        }
        for unit in [
            "- ",
            "> ",
            "# ",
            "\n- ",
            "**`a` *b* ** ",
            "`a`**b**",
            "_a_ ",
        ] {
            let shown = title(&unit.repeat(100_000)).plain;
            assert!(shown.chars().count() <= 200, "{unit}");
        }
        let nested = format!("{}x{}", "[".repeat(900), "](u)".repeat(270));
        assert!(title(&nested).plain.chars().count() <= 200);
        assert!(started.elapsed() < std::time::Duration::from_secs(30));
    }
}
