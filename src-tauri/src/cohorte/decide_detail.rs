//! What there is to decide on a ticket (specs/see-what-there-is-to-decide-in-a-decide-tab.md):
//! `detail.decide` and `detail.red` of `ticket show --detail`, read into the contract's shapes.
//! Every text comes from a CI or an agent and is sanitized (SEC-1). Pure.

use super::detail::{at, cost};
use super::lead_ask::prose;
use serde::Serialize;
use serde_json::Value;

const MAX_TEXT: usize = 4_000;
const MAX_LIST: usize = 100;
const MAX_ERRORS: usize = 20;
const MAX_ERROR: usize = 1_000;
const MAX_NOTE: usize = 1_000;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohortePoint {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(rename = "where", skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    pub what: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteItem {
    pub item: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteUnproven {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deferred: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteProvenId {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// `total` = `not_proven` + `proven` + `unknown`.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteProof {
    pub total: u64,
    pub not_proven: u64,
    pub proven: u64,
    pub unknown: u64,
    pub open: Vec<CohorteUnproven>,
    pub proven_ids: Vec<CohorteProvenId>,
    pub proven_by: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteChoice {
    pub question: String,
    pub chosen: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteSeverity {
    pub severity: String,
    pub n: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteLeftAside {
    pub counts: Vec<CohorteSeverity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteDecide {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    pub points: Vec<CohortePoint>,
    pub items: Vec<CohorteItem>,
    pub criteria: CohorteProof,
    pub choices: Vec<CohorteChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_choices: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_aside: Option<CohorteLeftAside>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waited_ms: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// What Cohorte can do about red checks.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteRepair {
    Start,
    Ask,
    Off,
    Other,
    Gone,
    Unpushed,
    Late,
    Elsewhere,
    /// A word this build does not know, or none.
    Unknown,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteFailedJob {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    pub errors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteOtherJob {
    pub name: String,
    pub conclusion: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteRedChecks {
    pub pr: u64,
    pub failed: Vec<CohorteFailedJob>,
    pub other: Vec<CohorteOtherJob>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed: Option<u64>,
    pub repair: CohorteRepair,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// Reads one answer's parts, and remembers whether a limit left something out.
#[derive(Default)]
struct Reader {
    cut: bool,
}

impl Reader {
    fn text(&mut self, value: &Value, max: usize) -> Option<String> {
        prose(value, max, &mut self.cut)
    }

    fn word(&mut self, value: &Value) -> Option<String> {
        self.text(value, MAX_TEXT)
    }

    /// The entries `read` can use, at most `max`. Anything but an array has none.
    fn list<T>(
        &mut self,
        value: &Value,
        max: usize,
        mut read: impl FnMut(&mut Self, &Value) -> Option<T>,
    ) -> Vec<T> {
        let entries = value.as_array().into_iter().flatten();
        let mut list: Vec<T> = entries.filter_map(|entry| read(self, entry)).collect();
        self.cut |= list.len() > max;
        list.truncate(max);
        list
    }

    /// `n` of the entries Cohorte describes: it never lists more than it counts.
    fn counted<T>(&mut self, list: &mut Vec<T>, n: u64) {
        let n = usize::try_from(n).unwrap_or(usize::MAX);
        self.cut |= list.len() > n;
        list.truncate(n);
    }

    /// What is not said proven or not proven is unknown; the two counts are cut to the total.
    fn criteria(&mut self, decide: &Value, plan: &Value) -> CohorteProof {
        let count = |value: &Value| value.as_u64().unwrap_or_default();
        let total = count(&decide["criteria"]["total"]);
        let not_proven = count(&decide["criteria"]["open"]).min(total);
        let by = &decide["proven"];
        let proven = count(&by["n"]).min(total - not_proven);
        let mut open = self.list(&decide["unproven"], MAX_LIST, |r, c| {
            Some(CohorteUnproven {
                text: r.word(&c["text"])?,
                why: r.word(&c["why"]),
                deferred: c["deferred"].as_bool() == Some(true),
            })
        });
        self.counted(&mut open, not_proven);
        let mut proven_ids = self.list(&by["ids"], MAX_LIST, |r, id| {
            let planned = plan.as_array().into_iter().flatten();
            let text = planned
                .filter(|c| c["id"] == *id)
                .find_map(|c| r.word(&c["text"]));
            Some(CohorteProvenId {
                id: r.word(id)?,
                text,
            })
        });
        self.counted(&mut proven_ids, proven);
        CohorteProof {
            total,
            not_proven,
            proven,
            unknown: total - not_proven - proven,
            open,
            proven_ids,
            proven_by: self.list(&by["by"], MAX_LIST, |r, v| r.word(v)),
        }
    }

    /// `None`: Cohorte does not say, which is never "nothing".
    fn left_aside(&mut self, findings: &Value) -> Option<CohorteLeftAside> {
        findings["counts"].is_array().then(|| CohorteLeftAside {
            counts: self.list(&findings["counts"], MAX_LIST, |r, c| {
                Some(CohorteSeverity {
                    severity: r.word(&c["severity"])?,
                    n: c["n"].as_u64()?,
                })
            }),
            first: self.word(&findings["first"]),
        })
    }
}

fn millis_of(value: &Value) -> Option<u64> {
    let ms = value.as_f64().filter(|ms| ms.is_finite() && *ms >= 0.0)?;
    Some(ms.round() as u64)
}

/// `answer`: the whole `cohorte.ticket-detail/1` document.
pub(super) fn decide(answer: &Value) -> Option<CohorteDecide> {
    let decide = &answer["detail"]["decide"];
    if !decide.is_object() {
        return None;
    }
    let feature = &answer["feature"];
    let decided = &decide["decided"];
    let mut r = Reader::default();
    let points = r.list(&decide["points"], MAX_LIST, |r, p| {
        Some(CohortePoint {
            what: r.word(&p["what"])?,
            kind: r.word(&p["kind"]),
            place: r.word(&p["where"]),
            needs: r.word(&p["needs"]),
        })
    });
    let items = r.list(&decide["items"], MAX_LIST, |r, i| {
        Some(CohorteItem {
            item: r.word(&i["item"])?,
            why: r.word(&i["why"]),
            needs: r.word(&i["needs"]),
        })
    });
    let choices = r.list(&decided["choices"], MAX_LIST, |r, c| {
        Some(CohorteChoice {
            question: r.word(&c["question"])?,
            chosen: r.word(&c["chosen"])?,
            why: r.word(&c["why"]),
        })
    });
    let unread = r.word(&decide["unread"]);
    let criteria = r.criteria(decide, &feature["plan"]["criteria"]);
    let left_aside = r.left_aside(&decide["findings"]);
    Some(CohorteDecide {
        since: at(&feature["checkpoint"]["openedAt"]),
        ready: decide["kind"].as_str() == Some("ready"),
        unread,
        points,
        items,
        criteria,
        choices,
        small_choices: decided["steps"].as_u64().filter(|n| *n > 0),
        left_aside,
        cost_usd: cost(&feature["costUsd"]),
        work_ms: millis_of(&decide["time"]["workMs"]),
        waited_ms: millis_of(&decide["time"]["waitedMs"]),
        cut: r.cut,
    })
}

/// Cohorte says `start` in other phases too, where only `pr` can be repaired: at checkpoint 2
/// the same run is *Continue*'s.
fn repair_of(next: &Value, phase: Option<&str>) -> CohorteRepair {
    use CohorteRepair as R;
    match next.as_str() {
        Some("start") => match phase {
            Some("pr") => R::Start,
            Some("cp2") => R::Ask,
            _ => R::Unknown,
        },
        Some("ask") => R::Ask,
        Some("off") => R::Off,
        Some("other") => R::Other,
        Some("gone") => R::Gone,
        Some("unpushed") => R::Unpushed,
        Some("late") => R::Late,
        Some("elsewhere") => R::Elsewhere,
        _ => R::Unknown,
    }
}

/// `answer`: the same document. `None` too when it names no pull request.
pub(super) fn red(answer: &Value) -> Option<CohorteRedChecks> {
    let red = &answer["detail"]["red"];
    let pr = red["pr"].as_u64()?;
    let mut r = Reader::default();
    let failed = r.list(&red["failed"], MAX_LIST, |r, job| {
        Some(CohorteFailedJob {
            name: r.word(&job["name"])?,
            took_ms: millis_of(&job["tookMs"]),
            errors: r.list(&job["errors"], MAX_ERRORS, |r, e| r.text(e, MAX_ERROR)),
            why: r.word(&job["why"]),
        })
    });
    let other = r.list(&red["other"], MAX_LIST, |r, job| {
        Some(CohorteOtherJob {
            name: r.word(&job["name"])?,
            conclusion: r.word(&job["conclusion"]).unwrap_or_default(),
        })
    });
    let note = r.text(&red["note"], MAX_NOTE);
    Some(CohorteRedChecks {
        pr,
        failed,
        other,
        passed: red["passed"].as_u64(),
        repair: repair_of(&red["next"], answer["feature"]["phase"].as_str()),
        note,
        cut: r.cut,
    })
}

#[cfg(test)]
#[path = "decide_detail_tests.rs"]
mod tests;
