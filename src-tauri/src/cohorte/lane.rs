//! FR-7 (lane), FR-8 (order) and FR-11 (safety): a document's entries become the contract's rows.

use super::backlog::{Backlog, TicketOrder};
use super::document::{Document, Feature, Ticket, Wait};
use super::{comparable_root, title, CohorteAsk, CohorteLane, CohorteTicketRow, Member};
use serde_json::Value;
use std::collections::HashMap;

const MAX_TITLE: usize = 200;
const MAX_STATE: usize = 40;
const MAX_DETAIL: usize = 300;
const MAX_KEY: usize = 40;

/// What the FR-7 table reads about one ticket.
pub(super) struct Facts<'a> {
    pub(super) kind: Option<&'a str>,
    pub(super) phase: Option<&'a str>,
    pub(super) status: Option<&'a str>,
    /// Cohorte has a record of the ticket (`features[]`), with or without a phase.
    pub(super) record: bool,
    pub(super) checkpoint: bool,
    pub(super) waits: Vec<&'a str>,
    pub(super) driver: bool,
    /// Cohorte's `lost` flag; a `lost` wait says the same.
    pub(super) lost: bool,
}

/// A row with what FR-8 sorts it by beyond its own fields.
pub(super) struct Ranked {
    pub(super) row: CohorteTicketRow,
    /// Cohorte's own position in its document.
    position: usize,
    project_name: String,
    /// Set on a Backlog row of a grouped project, which has an order of its own.
    backlog: Option<TicketOrder>,
}

/// A status the list spec names.
pub(super) fn is_named_status(status: &str) -> bool {
    matches!(
        status,
        "validate"
            | "discussion"
            | "backlog"
            | "framing"
            | "building"
            | "checkpoint"
            | "pr"
            | "done"
            | "rejected"
    )
}

/// FR-7, first match wins. `None` = dropped.
pub(super) fn classify(facts: &Facts) -> Option<(CohorteLane, Option<CohorteAsk>)> {
    use CohorteAsk as Ask;
    use CohorteLane as Lane;

    if facts.kind == Some("epic") {
        return None;
    }
    let named = match facts.phase {
        Some(phase) => matches!(
            phase,
            "failed"
                | "cp1"
                | "cp2"
                | "cp3"
                | "framing"
                | "pr"
                | "provisioning"
                | "freezing"
                | "autopilot"
                | "shipping"
                | "merging"
                | "closing"
                | "done"
                | "abandoned"
        ),
        None => facts.status.is_some_and(is_named_status),
    };
    if !named {
        return Some((Lane::Unknown, None));
    }
    let needs = |ask| Some((Lane::NeedsYou, Some(ask)));
    let lane = |lane| Some((lane, None));

    if facts.phase == Some("failed") {
        return needs(Ask::Failed);
    }
    let gone = facts.lost || facts.waits.contains(&"lost");
    if gone
        && facts
            .phase
            .is_some_and(|p| !matches!(p, "done" | "abandoned"))
    {
        return needs(Ask::Lost);
    }
    if facts.waits.contains(&"question") {
        return needs(Ask::Question);
    }
    if facts.waits.contains(&"permission") {
        return needs(Ask::Permission);
    }
    if facts.checkpoint || matches!(facts.phase, Some("cp1" | "cp2" | "cp3")) {
        return needs(Ask::Checkpoint);
    }
    match facts.phase {
        Some("framing") if !facts.waits.is_empty() && !facts.driver => needs(Ask::Lead),
        Some("framing") => lane(Lane::Running),
        Some("pr") => lane(Lane::ReadyToMerge),
        Some("done" | "abandoned") => lane(Lane::Done),
        Some(_) if facts.waits.iter().all(|kind| *kind == "pr") => lane(Lane::Running),
        Some(_) => lane(Lane::Unknown),
        None => match facts.status {
            Some("validate") => needs(Ask::Validate),
            Some("checkpoint") => needs(Ask::Checkpoint),
            Some("discussion" | "backlog") => lane(Lane::Backlog),
            // With no record, Cohorte works on nothing: the status is the tracker's.
            Some("framing" | "building") if !facts.record => lane(Lane::Backlog),
            Some("framing" | "building") => lane(Lane::Running),
            Some("pr") => lane(Lane::ReadyToMerge),
            _ => lane(Lane::Done),
        },
    }
}

/// FR-11: control characters (and bidirectional overrides) out, then cut.
pub(super) fn sanitize(text: &str, max: usize) -> String {
    let chars = text.chars().map(|c| match c {
        '\n' | '\r' => ' ',
        c => c,
    });
    cleaned(chars, max)
}

/// The same, line breaks kept.
pub(super) fn sanitize_lines(text: &str, max: usize) -> String {
    cleaned(text.replace("\r\n", "\n").chars(), max)
}

fn cleaned(chars: impl Iterator<Item = char>, max: usize) -> String {
    chars
        .filter_map(|c| match c {
            '\t' => Some(' '),
            '\n' => Some('\n'),
            '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => None,
            c if c.is_control() => None,
            c => Some(c),
        })
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// An RFC 3339 time as epoch ms.
pub(super) fn millis(text: &str) -> Option<u64> {
    let at = chrono::DateTime::parse_from_rfc3339(text).ok()?;
    u64::try_from(at.timestamp_millis()).ok()
}

/// `text` sanitized, or nothing when that leaves it blank.
pub(super) fn quoted(text: Option<&str>, max: usize) -> Option<String> {
    text.map(|t| sanitize(t, max)).filter(|t| !t.is_empty())
}

/// The number in Cohorte's `cp1` / `cp2` / `cp3`; anything else names none.
fn checkpoint_number(word: Option<&str>) -> Option<u8> {
    match word? {
        "cp1" => Some(1),
        "cp2" => Some(2),
        "cp3" => Some(3),
        _ => None,
    }
}

/// One ticket as the document spreads it over `tickets[]` and `features[]`.
pub(super) struct Entry<'a> {
    pub(super) member: &'a Member,
    pub(super) id: &'a str,
    pub(super) ticket: Option<&'a Ticket>,
    pub(super) feature: Option<&'a Feature>,
}

/// The rows of one document that belong to `members`, unsorted.
pub(super) fn rows(document: &Document, members: &[Member]) -> Vec<Ranked> {
    let (roots, entries) = entries(document, members);
    let backlog = document.grouped.then(|| Backlog::new(&entries));
    entries
        .iter()
        .enumerate()
        .filter_map(|(position, entry)| {
            let mut ranked = ranked(document, &roots, position, entry)?;
            if let Some(backlog) = &backlog {
                let row = &mut ranked.row;
                row.epic = backlog.epic_of(entry).map(|id| sanitize(id, MAX_TITLE));
                row.waits_for = backlog
                    .waits_for(entry)
                    .into_iter()
                    .map(|id| sanitize(id, MAX_TITLE))
                    .collect();
                ranked.backlog = (row.lane == CohorteLane::Backlog).then(|| backlog.order(entry));
            }
            Some(ranked)
        })
        .collect()
}

/// The tickets of one document that belong to `members`, in Cohorte's order.
pub(super) fn entries<'a>(
    document: &'a Document,
    members: &'a [Member],
) -> (Roots<'a>, Vec<Entry<'a>>) {
    // A group shares its distro. Each root the document names is resolved once.
    let local = members.first().is_some_and(|m| m.local);
    let mut roots: Roots = HashMap::new();
    for root in (document.tickets.iter().map(|t| &t.project.root))
        .chain(document.features.iter().map(|f| &f.project.root))
        .chain(document.waiting.iter().map(|w| &w.project.root))
        .chain(document.runs.iter().map(|r| &r.project.root))
    {
        roots
            .entry(root)
            .or_insert_with(|| comparable_root(root, local));
    }
    let member_of = |root: &str| {
        let root = roots.get(root)?;
        members.iter().find(|m| &m.root == root)
    };
    let mut features: Vec<(&Member, &str, Option<&Feature>)> = document
        .features
        .iter()
        .filter_map(|f| {
            let member = member_of(&f.project.root)?;
            Some((member, f.ticket_id.as_deref().unwrap_or(&f.id), Some(f)))
        })
        .collect();

    // Cohorte's order: its tickets, then the features it lists no ticket for.
    let mut entries = Vec::new();
    for ticket in &document.tickets {
        let Some(member) = member_of(&ticket.project.root) else {
            continue;
        };
        let feature = features
            .iter_mut()
            .find(|(m, id, _)| m.project_id == member.project_id && *id == ticket.id)
            .and_then(|(_, _, f)| f.take());
        entries.push(Entry {
            member,
            id: &ticket.id,
            ticket: Some(ticket),
            feature,
        });
    }
    entries.extend(features.into_iter().filter_map(|(member, id, feature)| {
        feature.map(|f| Entry {
            member,
            id,
            ticket: None,
            feature: Some(f),
        })
    }));
    (roots, entries)
}

/// The document's roots, as written → comparable.
pub(super) type Roots<'a> = HashMap<&'a str, Vec<String>>;

/// The waits about one ticket. A `question` or a `permission` carries a run id in `ref`, so it is
/// matched on `feature` alone.
fn waits_of<'a>(document: &'a Document, roots: &Roots, entry: &Entry) -> Vec<&'a Wait> {
    let feature = entry.feature.map_or(entry.id, |f| f.id.as_str());
    document
        .waiting
        .iter()
        .filter(|w| match w.kind.as_deref() {
            Some("question" | "permission") => w.feature.as_deref() == Some(feature),
            _ => w.feature.as_deref().or(w.reference.as_deref()) == Some(entry.id),
        })
        .filter(|w| roots.get(w.project.root.as_str()) == Some(&entry.member.root))
        .collect()
}

/// FR-7: what the last known state says about a lost ticket.
pub(super) fn is_lost(document: &Document, roots: &Roots, entry: &Entry) -> bool {
    entry.feature.is_some_and(Feature::is_lost)
        || waits_of(document, roots, entry)
            .iter()
            .any(|w| w.kind.as_deref() == Some("lost"))
}

fn ranked(document: &Document, roots: &Roots, position: usize, entry: &Entry) -> Option<Ranked> {
    let Entry {
        member,
        id,
        ticket,
        feature,
    } = *entry;
    let waits: Vec<&Wait> = waits_of(document, roots, entry);
    let phase = feature.and_then(|f| f.phase.as_deref());
    let status = ticket.and_then(|t| t.status.as_deref());
    let (lane, ask) = classify(&Facts {
        kind: ticket.and_then(|t| t.kind.as_deref()),
        phase,
        status,
        record: feature.is_some(),
        checkpoint: feature.is_some_and(|f| !f.checkpoint.is_null()),
        waits: waits
            .iter()
            .map(|w| w.kind.as_deref().unwrap_or_default())
            .collect(),
        driver: feature.is_some_and(|f| !f.driver.is_null()),
        lost: feature.is_some_and(Feature::is_lost),
    })?;
    // The wait the row quotes: the question when there is one; a lost ticket only its `lost` wait.
    let of_kind = |kind| waits.iter().find(move |w| w.kind.as_deref() == Some(kind));
    let wait = if ask == Some(CohorteAsk::Lost) {
        of_kind("lost")
    } else {
        of_kind("question")
            .or_else(|| of_kind("permission"))
            .or_else(|| waits.first())
    };
    let id_text = sanitize(id, MAX_TITLE);
    let (title, title_parts) = ticket
        .and_then(|t| t.title.as_deref())
        .or_else(|| feature.and_then(|f| f.title.as_deref()))
        .map(|t| title::line(t, MAX_TITLE))
        .filter(|t| !t.plain.is_empty())
        .map_or_else(|| (id_text.clone(), None), |t| (t.plain, t.parts));
    let at_checkpoint = ask == Some(CohorteAsk::Checkpoint);
    let checkpoint = feature.filter(|_| at_checkpoint).map(|f| &f.checkpoint);
    let number = checkpoint
        .and_then(|c| checkpoint_number(c.get("kind").and_then(Value::as_str)))
        .or_else(|| checkpoint_number(phase.filter(|_| at_checkpoint)));
    // What a permission asks is shown as asked; any other reason loses its marks.
    let read = |text: Option<&str>| {
        if ask == Some(CohorteAsk::Permission) {
            quoted(text, MAX_DETAIL).map(|asked| (asked, None))
        } else {
            text.map(|t| title::line(t, MAX_DETAIL))
                .filter(|t| !t.plain.is_empty())
                .map(|t| (t.plain, t.parts))
        }
    };
    // The checkpoint's own reason first, else the wait's.
    let (detail, detail_parts) = checkpoint
        .and_then(|c| read(c.get("reason").and_then(Value::as_str)))
        .or_else(|| read(wait.and_then(|w| w.detail.as_deref())))
        .map_or((None, None), |(detail, parts)| (Some(detail), parts));

    Some(Ranked {
        position,
        project_name: member.name.to_lowercase(),
        backlog: None,
        row: CohorteTicketRow {
            id: id_text,
            project_id: member.project_id.clone(),
            title,
            title_parts,
            lane,
            ask,
            state: sanitize(phase.or(status).unwrap_or_default(), MAX_STATE),
            key: quoted(ticket.and_then(|t| t.key.as_str()), MAX_KEY),
            checkpoint: number,
            detail,
            detail_parts,
            pr: feature.and_then(|f| f.pr.get("number")?.as_u64()),
            waiting_since: wait.and_then(|w| w.at.as_deref()).and_then(millis),
            epic: None,
            waits_for: Vec::new(),
        },
    })
}

/// FR-8.
pub(super) fn ordered(mut rows: Vec<Ranked>) -> Vec<CohorteTicketRow> {
    // Needs you: the longest wait first, undated last. Elsewhere: Cohorte's order.
    let key = |r: &Ranked| {
        if r.row.lane == CohorteLane::NeedsYou {
            r.row.waiting_since.unwrap_or(u64::MAX)
        } else {
            r.position as u64
        }
    };
    // In the Backlog, the projects that are not grouped come first, as today.
    rows.sort_by(|a, b| {
        a.row
            .lane
            .cmp(&b.row.lane)
            .then_with(|| a.backlog.is_some().cmp(&b.backlog.is_some()))
            .then_with(|| match (a.backlog, b.backlog) {
                (Some(x), Some(y)) => (&a.project_name, x).cmp(&(&b.project_name, y)),
                _ => key(a)
                    .cmp(&key(b))
                    .then_with(|| a.project_name.cmp(&b.project_name)),
            })
            .then_with(|| a.row.id.cmp(&b.row.id))
            .then_with(|| a.row.project_id.cmp(&b.row.project_id))
    });
    rows.into_iter().map(|r| r.row).collect()
}

#[cfg(test)]
mod tests {
    use super::super::document::{parse_hello, Hello};
    use super::*;
    use serde_json::{json, Value};
    use CohorteAsk as A;
    use CohorteLane as L;

    fn facts<'a>(phase: Option<&'a str>, status: Option<&'a str>) -> Facts<'a> {
        Facts {
            kind: Some("feature"),
            phase,
            status,
            record: phase.is_some(),
            checkpoint: false,
            waits: Vec::new(),
            driver: false,
            lost: false,
        }
    }

    fn phase(p: &str) -> Facts<'_> {
        facts(Some(p), Some("building"))
    }

    #[test]
    fn rule_1_an_epic_is_dropped() {
        let mut f = phase("failed");
        f.kind = Some("epic");
        assert_eq!(classify(&f), None);
    }

    #[test]
    fn rule_2_an_unnamed_phase_or_status_is_unknown_even_with_a_question() {
        for mut f in [
            phase("acceptance"),
            facts(None, Some("parked")),
            facts(None, None),
        ] {
            f.waits = vec!["question"];
            f.checkpoint = true;
            assert_eq!(classify(&f), Some((L::Unknown, None)));
        }
    }

    #[test]
    fn a_lost_ticket_needs_you_in_every_named_phase_but_the_finished_ones() {
        for p in [
            "cp1",
            "cp2",
            "cp3",
            "framing",
            "pr",
            "provisioning",
            "freezing",
            "autopilot",
            "shipping",
            "merging",
            "closing",
        ] {
            let lost = |flag: bool, waits: Vec<&'static str>| {
                let mut f = phase(p);
                f.lost = flag;
                f.waits = waits;
                classify(&f)
            };
            let expected = Some((L::NeedsYou, Some(A::Lost)));
            assert_eq!(lost(true, vec![]), expected, "{p} flag");
            assert_eq!(lost(false, vec!["lost"]), expected, "{p} wait");
            // It wins over a question, a checkpoint and a waiting lead.
            assert_eq!(lost(true, vec!["question", "lead"]), expected, "{p}");
            assert_ne!(lost(false, vec![]), expected, "{p} not lost");
        }
        for (p, expected) in [
            ("failed", (L::NeedsYou, Some(A::Failed))),
            ("done", (L::Done, None)),
            ("abandoned", (L::Done, None)),
            ("acceptance", (L::Unknown, None)),
        ] {
            let mut f = phase(p);
            f.lost = true;
            f.waits = vec!["lost"];
            assert_eq!(classify(&f), Some(expected), "{p}");
        }
    }

    const LOST: &str = include_str!("fixtures/v1.9.0/hello-lost.synthetic.ndjson");

    #[test]
    fn lost_rows_quote_the_lost_wait_and_a_bad_flag_is_not_lost() {
        let document = read(LOST.trim());
        let tickets = ordered(rows(&document, &[member("p1", "app", "/w/app")]));
        let of = |id: &str| tickets.iter().find(|t| t.id == id).expect(id);
        let asked = of("f-asked");
        assert_eq!((asked.lane, asked.ask), (L::NeedsYou, Some(A::Lost)));
        assert_eq!(asked.checkpoint, None);
        assert_eq!(
            asked.detail.as_deref(),
            Some("The process driving this ticket is gone")
        );
        assert_eq!(asked.waiting_since, millis("2026-12-20T11:00:00.000Z"));
        // Flag alone: no reason to quote, not another wait's.
        let gone = of("f-gone");
        assert_eq!(gone.ask, Some(A::Lost));
        assert_eq!((gone.detail.as_deref(), gone.waiting_since), (None, None));
        assert_eq!(of("f-wait-only").ask, Some(A::Lost));
        assert_eq!(of("f-done").lane, L::Done);
        assert_eq!((of("f-alive").lane, of("f-alive").ask), (L::Running, None));
        assert_eq!(serde_json::to_value(gone).unwrap()["ask"], json!("lost"));
    }

    #[test]
    fn rules_3_to_5_what_needs_an_answer() {
        let mut f = phase("failed");
        f.waits = vec!["question"];
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Failed))));
        let mut f = phase("cp1");
        f.waits = vec!["pr", "question"];
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Question))));
        for p in ["cp1", "cp2", "cp3"] {
            assert_eq!(
                classify(&phase(p)),
                Some((L::NeedsYou, Some(A::Checkpoint)))
            );
        }
        let mut f = phase("autopilot");
        f.checkpoint = true;
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Checkpoint))));
    }

    #[test]
    fn a_permission_ranks_as_a_question_which_wins() {
        let mut f = phase("cp2");
        f.waits = vec!["pr", "permission"];
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Permission))));
        f.waits.push("question");
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Question))));
    }

    #[test]
    fn a_permission_is_matched_on_its_feature_never_on_its_ref() {
        let asked = |wait: Value| {
            let line = json!({
                "schema": "cohorte.watch-event/1",
                "type": "hello",
                "tickets": [{"project": {"root": "/w/app"}, "id": "t", "status": "building"}],
                "features": [{"project": {"root": "/w/app"}, "id": "f", "ticketId": "t",
                              "phase": "autopilot"}],
                "waiting": [wait],
            });
            let document = read(&line.to_string());
            let tickets = ordered(rows(&document, &[member("p1", "app", "/w/app")]));
            serde_json::to_value(&tickets[0]).unwrap()
        };
        let row = asked(json!({"project": {"root": "/w/app"}, "kind": "permission",
                               "ref": "run-9", "feature": "f", "detail": "rm -rf build"}));
        assert_eq!(
            (row["lane"].as_str(), row["ask"].as_str()),
            (Some("needsYou"), Some("permission"))
        );
        assert_eq!(row["detail"], "rm -rf build");
        // Without a `feature` it belongs to no ticket, whatever `ref` says.
        for kind in ["permission", "question"] {
            let row = asked(json!({"project": {"root": "/w/app"}, "kind": kind, "ref": "t"}));
            assert_eq!(row["lane"], "running", "{kind}");
        }
        // A kind nobody knows never fails the reading.
        let row = asked(json!({"project": {"root": "/w/app"}, "kind": "telepathy",
                               "feature": "t"}));
        assert_eq!(row["lane"], "unknown");
    }

    #[test]
    fn rules_6_and_7_a_lead_needs_you_only_once_it_stopped_working() {
        let mut f = phase("framing");
        f.waits = vec!["anything"];
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Lead))));
        f.driver = true;
        assert_eq!(classify(&f), Some((L::Running, None)));
        assert_eq!(classify(&phase("framing")), Some((L::Running, None)));
    }

    #[test]
    fn rules_8_to_11_the_other_phases() {
        assert_eq!(classify(&phase("pr")), Some((L::ReadyToMerge, None)));
        for p in [
            "provisioning",
            "freezing",
            "autopilot",
            "shipping",
            "merging",
            "closing",
        ] {
            assert_eq!(classify(&phase(p)), Some((L::Running, None)), "{p}");
            let mut f = phase(p);
            f.waits = vec!["pr"];
            assert_eq!(classify(&f), Some((L::Running, None)), "{p}");
            f.waits = vec!["pr", "gate"];
            assert_eq!(classify(&f), Some((L::Unknown, None)), "{p}");
        }
        for p in ["done", "abandoned"] {
            assert_eq!(classify(&phase(p)), Some((L::Done, None)));
        }
    }

    #[test]
    fn rules_12_and_13_a_ticket_with_no_feature_goes_by_its_status() {
        let of = |s| classify(&facts(None, Some(s)));
        assert_eq!(of("validate"), Some((L::NeedsYou, Some(A::Validate))));
        assert_eq!(of("checkpoint"), Some((L::NeedsYou, Some(A::Checkpoint))));
        assert_eq!(of("pr"), Some((L::ReadyToMerge, None)));
        // With no record, nothing is working on a ticket the tracker says is in progress.
        for s in ["discussion", "backlog", "framing", "building"] {
            assert_eq!(of(s), Some((L::Backlog, None)), "{s}");
        }
        for s in ["done", "rejected"] {
            assert_eq!(of(s), Some((L::Done, None)));
        }
    }

    #[test]
    fn a_record_without_a_phase_keeps_the_lane_of_its_status() {
        for s in ["framing", "building"] {
            let mut f = facts(None, Some(s));
            f.record = true;
            assert_eq!(classify(&f), Some((L::Running, None)), "{s}");
        }
    }

    #[test]
    fn a_question_and_a_lost_wait_still_win() {
        let mut f = facts(None, Some("building"));
        f.waits = vec!["question"];
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Question))));
        // A record framed in the user's own session: no driver, nothing waiting.
        assert_eq!(classify(&phase("framing")), Some((L::Running, None)));
        let mut f = phase("framing");
        f.waits = vec!["lost"];
        assert_eq!(classify(&f), Some((L::NeedsYou, Some(A::Lost))));
    }

    #[test]
    fn a_ticket_of_the_feed_is_backlog_until_cohorte_has_a_record_of_it() {
        for status in ["framing", "building"] {
            let none = row(json!({ "status": status }), None, Vec::new());
            assert_eq!(none["lane"], "backlog", "{status}");
            assert_eq!(none["state"], status);
            let taken = row(json!({ "status": status }), Some(json!({})), Vec::new());
            assert_eq!(taken["lane"], "running", "{status}");
        }
    }

    #[test]
    fn a_title_loses_its_marks_and_a_blank_one_falls_back_to_the_id() {
        let of = |title: &str| {
            row(
                json!({"status": "backlog", "title": title}),
                None,
                Vec::new(),
            )["title"]
                .clone()
        };
        assert_eq!(of("**Add** `x_y`"), "Add x_y");
        assert_eq!(of("` `"), "t");
    }

    #[test]
    fn sanitizing_strips_controls_and_cuts_by_characters() {
        assert_eq!(sanitize("a\u{1b}[31m\nb\u{202e}c\u{0}", 100), "a[31m bc");
        assert_eq!(sanitize("éééé", 2), "éé");
    }

    const CAPTURE: &str = include_str!("fixtures/v1.0.1/watch-pr-merged.ndjson");
    const SYNTHETIC: &str = include_str!("fixtures/v1.0.1/hello-waits.synthetic.ndjson");

    fn read(line: &str) -> Document {
        match parse_hello(line) {
            Hello::Read(document) => document,
            other => panic!("not a hello: {other:?}"),
        }
    }

    fn member(id: &str, name: &str, root: &str) -> Member {
        Member::new(id, name, root)
    }

    #[test]
    fn the_capture_lands_in_its_lanes_in_cohortes_order() {
        let document = read(CAPTURE.lines().next().unwrap());
        let members = [member("p1", "app", "/tmp/cohorte-sandbox/app43/")];
        let tickets = ordered(rows(&document, &members));
        let got: Vec<_> = tickets.iter().map(|t| (t.id.as_str(), t.lane)).collect();
        assert_eq!(
            got,
            vec![
                ("prb-6-base-with-script", L::Running),
                ("prb-5-base-without-script", L::Running),
                ("adopt-43", L::ReadyToMerge),
                ("prb-4-multiply-two-numbers", L::Backlog),
                ("prb-7-to-reject", L::Done),
            ]
        );
        let adopted = &tickets[2];
        assert_eq!(adopted.state, "pr");
        assert_eq!(adopted.pr, Some(2));
        assert_eq!(adopted.project_id, "p1");
        assert_eq!(
            adopted.detail.as_deref(),
            Some("PR #2 open — merge it, or tell cohorte to")
        );
        assert_eq!(adopted.waiting_since, Some(1_797_189_381_137));
        assert_eq!(tickets[4].state, "rejected");
    }

    #[test]
    fn waits_checkpoints_and_leads_are_read_and_the_longest_wait_comes_first() {
        let document = read(SYNTHETIC.trim());
        let tickets = ordered(rows(&document, &[member("p1", "app", "/w/app")]));
        let got: Vec<_> = tickets
            .iter()
            .map(|t| (t.id.as_str(), t.lane, t.ask))
            .collect();
        assert_eq!(
            got,
            vec![
                ("f-lead", L::NeedsYou, Some(A::Lead)),
                ("f-question", L::NeedsYou, Some(A::Question)),
                // Undated: after the dated ones, by id.
                ("f-cp", L::NeedsYou, Some(A::Checkpoint)),
                ("f-failed", L::NeedsYou, Some(A::Failed)),
                ("t-validate", L::NeedsYou, Some(A::Validate)),
                ("f-busy", L::Running, None),
                ("f-odd", L::Unknown, None),
                ("f-wait", L::Unknown, None),
            ]
        );
        let question = &tickets[1];
        assert_eq!(question.title, "Asks[31m a question");
        assert_eq!(question.state, "autopilot");
        assert_eq!(tickets[0].title, "f-lead", "no title falls back to the id");
        assert_eq!(tickets[7].waiting_since, None);
    }

    #[test]
    fn roots_of_other_projects_are_dropped() {
        let document = read(SYNTHETIC.trim());
        assert!(rows(&document, &[member("p1", "x", "/w/none")]).is_empty());
    }

    // Unix-only: creating a symlink on Windows needs a privilege the runner's account may lack.
    #[cfg(unix)]
    #[test]
    fn a_symlinked_project_root_matches_the_resolved_root_cohorte_reports() {
        let dir = super::super::testutil::TempDir::new("symlink");
        dir.write("real/PIPELINE.md", "");
        std::os::unix::fs::symlink(dir.path("real"), dir.path("link")).unwrap();
        let resolved = std::fs::canonicalize(dir.path("real")).unwrap();
        let resolved = resolved.to_string_lossy();
        let line = |root: &str| {
            format!(
                r#"{{"schema":"cohorte.watch-event/1","type":"hello","tickets":[{{"project":{{"root":"{root}"}},"id":"a","status":"backlog"}}],"waiting":[{{"project":{{"root":"{root}"}},"ref":"a","detail":"why"}}]}}"#
            )
        };
        let through_link = [member("p1", "app", &dir.path("link"))];
        // Resolved (what Cohorte does) and spelled as the project has it.
        for root in [resolved.as_ref(), &dir.path("link")] {
            let tickets = ordered(rows(&read(&line(root)), &through_link));
            assert_eq!(tickets.len(), 1, "{root}");
            assert_eq!(tickets[0].detail.as_deref(), Some("why"), "{root}");
        }
    }

    #[test]
    fn equal_positions_across_documents_tie_by_project_name_then_id() {
        let line = |root: &str, id: &str| {
            format!(
                r#"{{"schema":"cohorte.watch-event/1","type":"hello","tickets":[{{"project":{{"root":"{root}"}},"id":"{id}","status":"backlog"}}]}}"#
            )
        };
        let mut all = rows(&read(&line("/w/z", "a")), &[member("p2", "Zulu", "/w/z")]);
        all.extend(rows(
            &read(&line("/w/a", "b")),
            &[member("p1", "alpha", "/w/a")],
        ));
        let ids: Vec<_> = ordered(all).into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["b", "a"]);
    }

    /// The row a hand-written document gives for ticket `t`, as the webview receives it.
    fn row(ticket: Value, feature: Option<Value>, waits: Vec<Value>) -> Value {
        let at_root = |mut entry: Value| {
            entry["project"] = json!({"root": "/w/app"});
            entry
        };
        let mut ticket = at_root(ticket);
        ticket["id"] = json!("t");
        let features: Vec<Value> = feature
            .into_iter()
            .map(|f| {
                let mut f = at_root(f);
                f["id"] = json!("t");
                f
            })
            .collect();
        let waits: Vec<Value> = waits
            .into_iter()
            .map(|w| {
                let mut w = at_root(w);
                w["ref"] = json!("t");
                if matches!(w["kind"].as_str(), Some("question" | "permission")) {
                    w["ref"] = json!("run-1");
                    w["feature"] = json!("t");
                }
                w
            })
            .collect();
        let line = json!({
            "schema": "cohorte.watch-event/1",
            "type": "hello",
            "tickets": [ticket],
            "features": features,
            "waiting": waits,
        });
        let document = read(&line.to_string());
        let mut tickets = ordered(rows(&document, &[member("p1", "app", "/w/app")]));
        assert_eq!(tickets.len(), 1);
        serde_json::to_value(tickets.remove(0)).unwrap()
    }

    fn at_checkpoint(phase: &str, checkpoint: Value) -> Value {
        row(
            json!({"status": "building"}),
            Some(json!({"phase": phase, "checkpoint": checkpoint})),
            Vec::new(),
        )
    }

    #[test]
    fn the_checkpoint_number_is_its_kind_else_the_phase_and_never_guessed() {
        let number = |phase, checkpoint| at_checkpoint(phase, checkpoint)["checkpoint"].clone();
        // `kind` wins over `phase`.
        assert_eq!(number("cp1", json!({"kind": "cp3"})), 3);
        assert_eq!(number("autopilot", json!({"kind": "cp2"})), 2);
        // `phase` alone.
        for (phase, n) in [("cp1", 1), ("cp2", 2), ("cp3", 3)] {
            assert_eq!(number(phase, Value::Null), n, "{phase}");
        }
        // An unknown or ill-typed `kind` falls back to the phase, else says nothing.
        for kind in [json!("cp4"), json!(2), Value::Null] {
            assert_eq!(number("cp2", json!({ "kind": kind })), 2, "{kind}");
            let unnumbered = at_checkpoint("autopilot", json!({ "kind": kind }));
            assert_eq!(unnumbered["ask"], "checkpoint");
            assert!(unnumbered.get("checkpoint").is_none(), "{kind}");
        }
    }

    #[test]
    fn only_a_checkpoint_ask_carries_a_number() {
        let status_only = row(json!({"status": "checkpoint"}), None, Vec::new());
        assert_eq!(status_only["ask"], "checkpoint");
        assert!(status_only.get("checkpoint").is_none());

        let question = row(
            json!({}),
            Some(json!({"phase": "cp2", "checkpoint": {"kind": "cp2", "reason": "why"}})),
            vec![json!({"kind": "question", "detail": "Which one?"})],
        );
        assert_eq!(question["ask"], "question");
        assert!(question.get("checkpoint").is_none());
        assert_eq!(question["detail"], "Which one?");
    }

    #[test]
    fn a_checkpoint_quotes_its_own_reason_then_the_waits() {
        let detail = |reason: Value| {
            row(
                json!({}),
                Some(json!({"phase": "cp2", "checkpoint": {"reason": reason}})),
                vec![json!({"kind": "gate", "detail": "the wait's"})],
            )["detail"]
                .clone()
        };
        assert_eq!(detail(json!("tests\nfail\u{1b}")), "tests fail");
        for none in [json!(" \n "), json!(""), Value::Null, json!(7)] {
            assert_eq!(detail(none.clone()), "the wait's", "{none}");
        }
        let cut = detail(json!("é".repeat(400)));
        assert_eq!(cut.as_str().unwrap().chars().count(), 300);
        // With no wait at all, the reason is still there, or nothing is.
        let alone = at_checkpoint("cp2", json!({"reason": "alone"}));
        assert_eq!(alone["detail"], "alone");
        let silent = at_checkpoint("cp2", json!({"reason": "  "}));
        assert!(silent.get("detail").is_none());
    }

    #[test]
    fn the_key_is_sanitized_and_a_bad_one_never_drops_the_ticket() {
        let of = |ticket| row(ticket, None, Vec::new());
        assert_eq!(
            of(json!({"status": "backlog", "key": "FRAN-133"}))["key"],
            "FRAN-133"
        );
        assert_eq!(
            of(json!({"status": "backlog", "key": " FRAN\u{202e}-1\u{0} "}))["key"],
            "FRAN-1"
        );
        let cut = of(json!({"status": "backlog", "key": "k".repeat(60)}));
        assert_eq!(cut["key"], "k".repeat(40));
        assert!(of(json!({"status": "backlog"})).get("key").is_none());
        for bad in [Value::Null, json!(" \t "), json!(133), json!({"id": 1})] {
            let row = of(json!({"status": "backlog", "key": bad}));
            assert!(row.get("key").is_none(), "{bad}");
            assert_eq!(row["lane"], "backlog", "{bad}");
        }
    }

    #[test]
    fn the_captured_feed_has_no_keys() {
        let document = read(CAPTURE.lines().next().unwrap());
        let members = [member("p1", "app", "/tmp/cohorte-sandbox/app43/")];
        let tickets = ordered(rows(&document, &members));
        assert_eq!(tickets.len(), 5);
        assert!(tickets
            .iter()
            .all(|t| t.key.is_none() && t.checkpoint.is_none()));
    }

    #[test]
    fn a_row_serializes_to_the_contract_shape() {
        let document = read(SYNTHETIC.trim());
        let tickets = ordered(rows(&document, &[member("p1", "app", "/w/app")]));
        let lead = serde_json::to_value(&tickets[0]).unwrap();
        assert_eq!(lead["projectId"], "p1");
        assert_eq!(lead["lane"], "needsYou");
        assert_eq!(lead["ask"], "lead");
        assert!(lead["waitingSince"].is_u64());
        assert!(lead.get("pr").is_none());
        let odd = serde_json::to_value(&tickets[6]).unwrap();
        assert!(odd.get("ask").is_none() && odd.get("detail").is_none());
    }
}
