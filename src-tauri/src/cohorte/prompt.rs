//! What Cohorte prints before it decides (FR-4 of
//! specs/decide-with-a-button-not-a-terminal.md): its output as plain text, and the table of the
//! confirmations Francois recognises. Pure.

use super::decide::CohorteDecision;
use crate::extensions::strip_control_sequences;

/// One captured confirmation: the whole line the output of `decision` ends with when it waits for a
/// yes. `{title}` and `{id}` are the ticket's own; `{pid}` is any number.
pub(super) struct Prompt {
    pub(super) decision: CohorteDecision,
    pub(super) template: &'static str,
}

/// What names the ticket in a prompt, as the fresh read gave it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Names {
    /// The ticket's title as written: no mark taken out, nothing cut.
    pub(super) title: Option<String>,
    /// The feature's id.
    pub(super) id: Option<String>,
}

const fn row(decision: CohorteDecision, template: &'static str) -> Prompt {
    Prompt { decision, template }
}

/// One row per confirmation captured in `fixtures/v1.16.0`, never written from memory, help text or
/// guess. An approval with no words asks nothing: it has no row.
pub(super) const CAPTURED: &[Prompt] =
    {
        use CohorteDecision as D;
        &[
        row(D::Validate, "CP0 — validate \"{title}\" — type yes to confirm: "),
        row(D::Reject, "CP0 — reject \"{title}\" — type yes to confirm: "),
        row(D::Ship, "CP3 — ship {id} (opens the PR) — type yes to confirm: "),
        row(D::Merge, "Merge the PR of {id} — type yes to confirm: "),
        row(D::Defer, "CP2 defer on {id} — type yes to confirm: "),
        row(D::Reframe, "CP2 reframe on {id} — type yes to confirm: "),
        row(D::Abandon, "Abandon {id} — type yes to confirm: "),
        row(
            D::TakeOver,
            "Take over {id} (no live holder) — type yes to confirm: ",
        ),
        row(
            D::TakeOver,
            "Take over {id} from another process (pid {pid}, still running — it will no longer be \
             obeyed) — type yes to confirm: ",
        ),
    ]
    };

/// The terminal's output without its sequences and control characters, line breaks kept.
pub(super) fn clean(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let lines: Vec<String> = text.split('\n').map(strip_control_sequences).collect();
    lines.join("\n")
}

/// Whether the output ends with a confirmation of this decision about this ticket, and nothing more.
pub(super) fn recognise(
    table: &[Prompt],
    decision: CohorteDecision,
    names: &Names,
    cleaned: &str,
) -> bool {
    // Never past a line break: a finished line is not one that waits.
    let open = cleaned.trim_end_matches([' ', '\t', '\r']);
    let last = open.rsplit('\n').next().unwrap_or_default();
    table
        .iter()
        .any(|row| row.decision == decision && matches(row.template.trim_end(), names, last))
}

/// `line` is the template filled with these names, and nothing else.
fn matches(template: &str, names: &Names, line: &str) -> bool {
    // Split first, so that nothing a title holds is read as a placeholder.
    match template.split_once("{pid}") {
        None => fill(template, names).is_some_and(|whole| !whole.is_empty() && line == whole),
        Some((before, after)) => fill(before, names)
            .zip(fill(after, names))
            .and_then(|(before, after)| line.strip_prefix(&before)?.strip_suffix(&after))
            .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit())),
    }
}

/// `None`: the template names something the ticket does not give, or gives in a form no line holds.
fn fill(part: &str, names: &Names) -> Option<String> {
    let usable = |name: &Option<String>| {
        name.clone()
            .filter(|n| !n.is_empty() && !n.chars().any(char::is_control))
    };
    if let Some((before, after)) = part.split_once("{title}") {
        return Some(format!("{before}{}{after}", usable(&names.title)?));
    }
    if part.contains("{id}") {
        return Some(part.replace("{id}", &usable(&names.id)?));
    }
    Some(part.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use CohorteDecision as D;

    const ALL: [D; 11] = [
        D::Validate,
        D::Reject,
        D::Ship,
        D::Correct,
        D::Merge,
        D::Defer,
        D::Reframe,
        D::Abandon,
        D::TakeOver,
        D::Answer,
        D::Approve,
    ];

    /// Each capture, its decision, and the title or id it names.
    const CAPTURES: [(D, &str, &str); 9] = [
        (
            D::Validate,
            include_str!("fixtures/v1.16.0/prompt-validate.txt"),
            "Export the ledger",
        ),
        (
            D::Reject,
            include_str!("fixtures/v1.16.0/prompt-reject.txt"),
            "Print the agenda",
        ),
        (
            D::Ship,
            include_str!("fixtures/v1.16.0/prompt-ship.txt"),
            "rate-limit",
        ),
        (
            D::Merge,
            include_str!("fixtures/v1.16.0/prompt-merge.txt"),
            "audit-log",
        ),
        (
            D::Defer,
            include_str!("fixtures/v1.16.0/prompt-defer.txt"),
            "sync-calendar",
        ),
        (
            D::Reframe,
            include_str!("fixtures/v1.16.0/prompt-reframe.txt"),
            "bulk-edit",
        ),
        (
            D::Abandon,
            include_str!("fixtures/v1.16.0/prompt-abandon.txt"),
            "drop-importer",
        ),
        (
            D::TakeOver,
            include_str!("fixtures/v1.16.0/prompt-take-over.txt"),
            "retry-webhooks",
        ),
        (
            D::TakeOver,
            include_str!("fixtures/v1.16.0/prompt-take-over-held.txt"),
            "retry-mails",
        ),
    ];

    /// The ticket a capture is about: a title for the two decisions on it, else a feature id.
    fn names(decision: D, name: &str) -> Names {
        let of_title = matches!(decision, D::Validate | D::Reject);
        Names {
            title: of_title.then(|| name.to_string()),
            id: (!of_title).then(|| name.to_string()),
        }
    }

    /// Both names, so that only the line's own words tell the decisions apart.
    fn both(name: &str) -> Names {
        Names {
            title: Some(name.into()),
            id: Some(name.into()),
        }
    }

    fn known(decision: D, names: &Names, raw: &str) -> bool {
        recognise(CAPTURED, decision, names, &clean(raw.as_bytes()))
    }

    /// A capture, without the end of line of its file: the prompt as Cohorte leaves it, open.
    fn open(capture: &str) -> &str {
        capture.trim_end_matches(['\r', '\n'])
    }

    #[test]
    fn a_prompt_whose_line_is_finished_is_not_waiting() {
        for (decision, capture, name) in CAPTURES {
            let names = names(decision, name);
            for end in ["\n", "\r\n", " \n", "\n  ", "\r\n\u{1b}[?25h"] {
                let said = format!("{}{end}", open(capture));
                assert!(!known(decision, &names, &said), "{said:?}");
            }
            // Spaces, a tab or a return leave the line open.
            for end in ["", " ", "\t", "\r", " \r\u{1b}[K"] {
                let said = format!("{}{end}", open(capture));
                assert!(known(decision, &names, &said), "{said:?}");
            }
        }
    }

    #[test]
    fn each_capture_is_recognised_for_its_decision_and_no_other() {
        for (decision, capture, name) in CAPTURES {
            let capture = open(capture);
            assert!(
                known(decision, &names(decision, name), capture),
                "{capture}"
            );
            // As a terminal gives it, after what Cohorte printed before.
            let said = format!("3 files\r\n\u{1b}[1m{}\u{1b}[?25h", capture.trim_end());
            assert!(known(decision, &names(decision, name), &said), "{said}");
            for other in ALL.into_iter().filter(|d| *d != decision) {
                assert!(!known(other, &both(name), capture), "{other:?} {capture}");
            }
        }
    }

    #[test]
    fn another_ticket_is_never_accepted() {
        for (decision, capture, name) in CAPTURES {
            let capture = open(capture);
            for other in [
                format!("{name}-2"),
                name[1..].to_string(),
                name[..name.len() - 1].to_string(),
                String::new(),
            ] {
                assert!(
                    !known(decision, &names(decision, &other), capture),
                    "{other:?} {capture}"
                );
            }
            assert!(!known(decision, &Names::default(), capture), "{capture}");
        }
    }

    #[test]
    fn anything_but_the_whole_last_line_is_not_the_prompt() {
        for (decision, capture, name) in CAPTURES {
            let names = names(decision, name);
            let line = capture.trim_end();
            for said in [
                String::new(),
                // Quoted inside another line.
                format!("title: {line}"),
                format!("Ticket \"{line}\"\nContinue? "),
                // Something after it.
                format!("{line} yes"),
                format!("{line}\nrunning"),
                format!("{line}\nAre you sure? [yes/no] "),
                // A changed word.
                line.replace("type yes", "type y"),
            ] {
                assert!(!known(decision, &names, &said), "{said:?}");
            }
        }
    }

    #[test]
    fn the_process_of_a_held_ticket_is_digits_only() {
        let held = open(include_str!("fixtures/v1.16.0/prompt-take-over-held.txt"));
        let names = names(D::TakeOver, "retry-mails");
        assert!(known(D::TakeOver, &names, &held.replace("45636", "7")));
        for pid in ["", "n", "4 5", "-1", "45636x", "1, still running — pid 2"] {
            assert!(
                !known(D::TakeOver, &names, &held.replace("45636", pid)),
                "{pid:?}"
            );
        }
    }

    #[test]
    fn a_title_is_taken_as_it_is_written() {
        let capture = open(include_str!("fixtures/v1.16.0/prompt-validate.txt"));
        for title in ["a {id} {pid} {title}", "**bold** \"quoted\" `code`"] {
            let said = capture.replace("Export the ledger", title);
            assert!(known(D::Validate, &names(D::Validate, title), &said));
        }
        // A title that no single line holds.
        for title in ["a\nb", "a\tb"] {
            let said = capture.replace("Export the ledger", title);
            assert!(!known(D::Validate, &names(D::Validate, title), &said));
        }
    }

    #[test]
    fn an_approval_has_no_row() {
        assert!(CAPTURED.iter().all(|row| row.decision != D::Approve));
    }

    #[test]
    fn cleaning_keeps_the_line_breaks() {
        assert_eq!(clean(b"\x1b[32ma\x1b[0m\r\n\r\nb\x07\n"), "a\n\nb\n");
    }
}
