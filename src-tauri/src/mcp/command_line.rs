//! A command line ↔ `command` and `args` (FR-48).
//!
//! `profiles::parse_extra_args` removes backslashes, so it would break `C:\tools\srv.exe`. Here a
//! backslash is an ordinary character, except in `\"` inside double quotes.

/// A quote was never closed.
#[derive(Debug, PartialEq)]
pub struct Unclosed;

pub fn split(line: &str) -> Result<Vec<String>, Unclosed> {
    let mut words = Vec::new();
    // `None` between two words; `""` is a word of its own.
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some('"') if c == '\\' && chars.peek() == Some(&'"') => {
                chars.next();
                word.get_or_insert_default().push('"');
            }
            Some(q) if c == q => quote = None,
            Some(_) => word.get_or_insert_default().push(c),
            None if c.is_whitespace() => words.extend(word.take()),
            None if matches!(c, '"' | '\'') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err(Unclosed);
    }
    words.extend(word);
    Ok(words)
}

/// `split(&join(words)) == words`, whatever the words hold.
pub fn join<S: AsRef<str>>(words: impl IntoIterator<Item = S>) -> String {
    let quoted: Vec<String> = words.into_iter().map(|w| quoted(w.as_ref())).collect();
    quoted.join(" ")
}

fn quoted(word: &str) -> String {
    let special = |c: char| c.is_whitespace() || matches!(c, '"' | '\'');
    if !word.is_empty() && !word.contains(special) {
        return word.to_string();
    }
    // A backslash before the closing `"` would escape it.
    if !word.contains('"') && !word.ends_with('\\') {
        return format!("\"{word}\"");
    }
    // Nothing is special between `'`; a `'` itself goes between `"`. Touching parts are one word.
    word.split('\'')
        .map(|part| match part {
            "" => String::new(),
            part => format!("'{part}'"),
        })
        .collect::<Vec<_>>()
        .join("\"'\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        split(line).unwrap()
    }

    #[test]
    fn quotes_group_and_backslashes_are_ordinary() {
        for (line, expected) in [
            (r"npx  -y	srv ", vec!["npx", "-y", "srv"]),
            (
                r"C:\tools\srv.exe --dir D:\x\",
                vec![r"C:\tools\srv.exe", "--dir", r"D:\x\"],
            ),
            (
                r#""C:\Program Files\srv.exe" a"#,
                vec![r"C:\Program Files\srv.exe", "a"],
            ),
            (r"srv 'C:\my dir\' b", vec!["srv", r"C:\my dir\", "b"]),
            (
                r#"sh -c "echo \"hi\" 'x'""#,
                vec!["sh", "-c", r#"echo "hi" 'x'"#],
            ),
            (
                r#"a 'say "x"' --k="v w""#,
                vec!["a", r#"say "x""#, "--k=v w"],
            ),
            (r#"a "" ''"#, vec!["a", "", ""]),
            // Outside quotes the backslash is ordinary, and the quote opens a group.
            (r#"a \"b c\"""#, vec!["a", r#"\b c""#]),
            ("  ", vec![]),
        ] {
            assert_eq!(words(line), expected, "{line}");
        }
    }

    #[test]
    fn an_open_quote_is_refused() {
        for line in ["a \"b", "it's", r#"a "C:\dir\""#] {
            assert_eq!(split(line), Err(Unclosed), "{line}");
        }
    }

    #[test]
    fn plain_words_are_not_quoted() {
        assert_eq!(join(["npx", "-y", r"C:\x\srv.exe"]), r"npx -y C:\x\srv.exe");
        assert_eq!(
            join([r"C:\Program Files\x", "a"]),
            r#""C:\Program Files\x" a"#
        );
    }

    #[test]
    fn writing_a_line_back_gives_the_same_arguments() {
        // Every word of up to four of the characters that matter, alone and beside another.
        const ALPHABET: [char; 6] = ['a', ' ', '\\', '"', '\'', '\n'];
        let mut all = vec![String::new()];
        let mut last = all.clone();
        for _ in 0..4 {
            last = last
                .iter()
                .flat_map(|w| ALPHABET.map(|c| format!("{w}{c}")))
                .collect();
            all.extend(last.iter().cloned());
        }
        for word in &all {
            let args = [word.as_str(), "x", word];
            assert_eq!(words(&join(args)), args, "{word:?}");
        }
    }
}
