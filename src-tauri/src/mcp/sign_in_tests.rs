//! Sign-in end to end (specs/mcp-manager.md §9, the criteria of FRAN-123): a `claude` that really does
//! the OAuth exchange (`fixtures/fake-oauth-claude.cjs`), a real OAuth server on this machine
//! (`fixtures/fake-oauth-server.cjs`), and a browser played by `ureq`.
//!
//! Everything the fakes want kept secret starts with `canary-`.

use super::context::{Context, Hub, Timing};
use super::launch::Launch;
use super::notify::{self, Change};
use super::sign_in::{self, Outside, Pace};
use super::sign_in_record::SignInRecord;
use super::sign_out::sign_out;
use super::testutil::{alive, eventually, World};
use super::{
    snapshot, McpAuth, McpErrorDetail, McpEvent, McpManagerScope, McpManagerStatus, McpSignIn,
    McpSignInCancelReason, McpSignInEndReason as Reason, McpSignInPhase as Phase, Sensitive,
};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::{spawn, OwnedChild};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

macro_rules! fixture {
    ($name:literal) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/src/mcp/fixtures/", $name)
    };
}
const CLAUDE: &str = fixture!("fake-oauth-claude.cjs");
const SERVER: &str = fixture!("fake-oauth-server.cjs");
const LONG: Duration = Duration::from_secs(20);

/// What the person in front of the browser does.
#[derive(Clone, Copy, PartialEq)]
enum Browser {
    Approves,
    Declines,
    Ignores,
    /// The system could not open one.
    Missing,
}

struct Rig {
    hub: Arc<Hub>,
    events: Arc<Mutex<Vec<McpEvent>>>,
    /// Every link the core opened.
    opened: Arc<Mutex<Vec<String>>>,
    /// What FR-19 was told, with the CLI's pids still alive then.
    told: Arc<Mutex<Vec<(String, McpManagerScope, usize)>>>,
    pace: Pace,
    _oauth: OwnedChild,
    w: Arc<World>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.hub.stop_all();
    }
}

/// The page the browser lands on after the user approved: the address one would paste.
fn landing_page(link: &str) -> String {
    let browser = ureq::AgentBuilder::new().redirects(0).build();
    let page = browser.get(link).call().expect("the authorize page");
    page.header("location").expect("a way back").to_string()
}

fn browse(link: String) {
    std::thread::spawn(move || {
        let _ = ureq::get(&landing_page(&link)).call();
    });
}

impl Rig {
    /// `servers`: user servers, each on its own path of the OAuth server.
    fn new(servers: &[&str]) -> Self {
        Self::with_claude(servers, |dir, launch| {
            spawn("node").arg(CLAUDE).arg(dir).args(launch.args())
        })
    }

    fn with_claude(
        servers: &[&str],
        claude: impl Fn(&std::path::Path, &Launch) -> crate::process_util::CommandBuilder
            + Send
            + Sync
            + 'static,
    ) -> Self {
        let w = Arc::new(World::new());
        let oauth = spawn("node")
            .arg(SERVER)
            .arg(w.path("."))
            .start_owned()
            .unwrap();
        let port = || {
            std::fs::read_to_string(w.path("oauth-port"))
                .ok()
                .filter(|p| !p.is_empty())
        };
        eventually(|| port().is_some());
        let port = port().unwrap();
        let entries: serde_json::Map<_, _> = servers
            .iter()
            .map(|name| {
                let url = format!("http://127.0.0.1:{port}/{name}/mcp");
                (name.to_string(), json!({ "type": "http", "url": url }))
            })
            .collect();
        let trusted =
            |folder: &str| crate::session::trust_key(&w.path(folder).to_string_lossy(), "native");
        std::fs::create_dir_all(w.path("other/.git")).unwrap();
        w.set_claude_json(&json!({
            "mcpServers": entries,
            "projects": {
                trusted("repo"): { "hasTrustDialogAccepted": true },
                trusted("other"): { "hasTrustDialogAccepted": true },
            },
        }));

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let dir = w.path(".");
        let hub = Hub::new(
            Box::new(move |spec, launch| {
                claude(&dir, launch)
                    .env(
                        "CLAUDE_CONFIG_DIR",
                        spec.config_dir.as_deref().expect("never the real config"),
                    )
                    .current_dir(&spec.folder)
            }),
            Box::new(move |event| sink.lock().unwrap().push(event)),
            Timing {
                settle_every: Duration::from_millis(50),
                settle_for: LONG,
                watch_every: LONG,
                version: LONG,
                status: LONG,
                change: LONG,
                authenticate: LONG,
                reconnect: LONG,
            },
            SignInRecord::load(Some(w.path("app/mcp/sign-ins.json"))),
        );
        Rig {
            hub,
            events,
            opened: Arc::default(),
            told: Arc::default(),
            pace: Pace {
                status_every: Duration::from_millis(50),
                probe_every: Duration::from_millis(100),
                grace: Duration::from_millis(500),
                ..Pace::default()
            },
            _oauth: oauth,
            w,
        }
    }

    fn context(&self) -> Arc<Context> {
        self.hub.context(self.w.spec())
    }

    fn outside(&self, browser: Browser) -> Outside {
        let (opened, told, w) = (self.opened.clone(), self.told.clone(), self.w.clone());
        Outside {
            pace: self.pace,
            open: Box::new(move |link| {
                opened.lock().unwrap().push(link.to_string());
                match browser {
                    Browser::Approves => browse(link.into()),
                    Browser::Declines => browse(format!("{link}&decision=deny")),
                    Browser::Ignores => {}
                    Browser::Missing => {
                        return Err(std::io::Error::other(format!("no browser for {link}")))
                    }
                }
                Ok(())
            }),
            signed_in: Box::new(move |_, _, id, scope| {
                let running = w.pids().iter().filter(|p| alive(**p)).count();
                told.lock().unwrap().push((id.into(), scope, running));
            }),
        }
    }

    fn try_sign_in(&self, id: &str, browser: Browser) -> Result<McpSignIn, AppError> {
        sign_in::start(&self.hub, &self.context(), id, self.outside(browser))
    }

    fn sign_in(&self, id: &str, browser: Browser) -> McpSignIn {
        let sign_in = self.try_sign_in(id, browser).unwrap();
        assert_eq!((sign_in.phase, sign_in.reason), (Phase::Starting, None));
        sign_in
    }

    /// Every phase reported for this sign-in, oldest first.
    fn phases(&self, id: &str) -> Vec<(Phase, Option<Reason>)> {
        let events = self.events.lock().unwrap();
        let mine = events.iter().filter_map(|e| match e {
            McpEvent::SignIn { sign_in } if sign_in.id == id => {
                Some((sign_in.phase, sign_in.reason))
            }
            _ => None,
        });
        mine.collect()
    }

    fn reaches(&self, id: &str, phase: Phase) {
        eventually(|| self.phases(id).iter().any(|(p, _)| *p == phase));
    }

    fn ends_as(&self, id: &str, reason: Reason) {
        self.reaches(id, Phase::Ended);
        let phases = self.phases(id);
        assert_eq!(phases.last(), Some(&(Phase::Ended, Some(reason))));
        self.is_reported_once(id);
    }

    fn connects(&self, id: &str) {
        eventually(|| {
            self.phases(id)
                .iter()
                .any(|(p, _)| *p as u8 >= Phase::Connected as u8)
        });
        assert_eq!(self.phases(id).last(), Some(&(Phase::Connected, None)));
        self.is_reported_once(id);
    }

    fn is_reported_once(&self, id: &str) {
        let phases = self.phases(id);
        let over = |p: Phase| matches!(p, Phase::Connected | Phase::Ended);
        assert_eq!(phases.iter().filter(|(p, _)| over(*p)).count(), 1);
    }

    /// No process of the CLI is left, and nobody listens for the browser any more.
    fn nothing_is_left(&self) {
        eventually(|| self.w.pids().iter().all(|p| !alive(*p)));
        for entry in self.w.recorded("port") {
            assert!(!self.listens(&entry));
        }
    }

    fn listens(&self, entry: &Value) -> bool {
        let port = entry["port"].as_u64().unwrap() as u16;
        // Windows takes seconds to say that a closed port is closed.
        let connects = |at: std::net::SocketAddr| {
            std::net::TcpStream::connect_timeout(&at, Duration::from_millis(300)).is_ok()
        };
        connects(([127, 0, 0, 1], port).into())
            || connects((std::net::Ipv6Addr::LOCALHOST, port).into())
    }

    /// What a process opened now says, as the next turn of any session would find it.
    fn next_turn(&self, id: &str) -> snapshot::CliServer {
        let process = self.hub.open_sign_in_process(&self.context(), id).unwrap();
        let mut found = None;
        eventually(|| {
            let reply = process
                .request("mcp_status", Default::default(), LONG)
                .unwrap();
            let servers = snapshot::parse_status(reply.value()).unwrap();
            found = servers.into_iter().find(|s| s.id == id);
            found.as_ref().is_some_and(|s| s.status != "pending")
        });
        process.close();
        found.unwrap()
    }

    fn link(&self) -> String {
        self.opened.lock().unwrap().last().unwrap().clone()
    }

    fn status(&self, id: &str) -> (McpManagerStatus, McpAuth) {
        let snapshot = self.context().snapshot().unwrap();
        let server = snapshot.server(id).unwrap();
        (server.status, server.auth)
    }

    /// FR-57 and FR-59: whatever reaches the frontend or a `Debug`.
    fn nothing_leaked(&self, extra: &str) {
        let events = self.events.lock().unwrap();
        let mut seen = format!("{extra}{events:?}");
        for event in events.iter() {
            seen += &serde_json::to_string(event).unwrap();
        }
        seen += &std::fs::read_to_string(self.w.path("app/mcp/sign-ins.json")).unwrap_or_default();
        for secret in ["canary", "authorize", "/callback", "code_challenge"] {
            assert!(!seen.contains(secret), "{secret} leaked");
        }
        for entry in self.w.recorded("port") {
            let port = format!(":{}", entry["port"]);
            assert!(!seen.contains(&port), "the return port leaked");
        }
    }
}

fn detail(error: &AppError) -> Value {
    error.detail.clone().unwrap()
}

#[test]
fn signing_in_gives_the_next_turn_its_tools_and_tells_everyone() {
    let rig = Rig::new(&["linear"]);
    let watch = rig.hub.watch(&rig.context());
    // Another project of the same account, open too.
    let other = rig.hub.context(rig.w.spec_in("other", "acc"));
    rig.hub.watch(&other);
    rig.hub.settle(&other, "linear");
    rig.hub.settle(&rig.context(), "linear");
    assert_eq!(
        rig.status("linear"),
        (McpManagerStatus::NeedsSignIn, McpAuth::SignedOut)
    );
    assert_eq!(rig.next_turn("linear").status, "needs-auth");

    let sign_in = rig.sign_in("linear", Browser::Approves);
    assert_eq!(
        sign_in.host.as_deref().map(|h| h.starts_with("127.0.0.1")),
        Some(true)
    );
    assert_eq!(sign_in.deadline_at - sign_in.started_at, 300_000);
    assert_eq!(sign_in.context_id, watch.snapshot.context_id);
    rig.connects(&sign_in.id);
    assert_eq!(
        rig.phases(&sign_in.id)[..2],
        [(Phase::Starting, None), (Phase::Waiting, None)]
    );

    // The list it was started from, which did not see it by itself.
    eventually(|| rig.status("linear") == (McpManagerStatus::Connected, McpAuth::SignedIn));
    let snapshot = rig.context().snapshot().unwrap();
    assert!(snapshot.sign_ins.is_empty());
    let turn = rig.next_turn("linear");
    assert_eq!((turn.status.as_str(), turn.tools.len()), ("connected", 1));

    // Told once, while the process of the sign-in was still there (FR-36).
    let told = rig.told.lock().unwrap().clone();
    assert_eq!(told, [("linear".to_string(), McpManagerScope::User, 3)]);
    notify::update_contexts(
        &rig.hub,
        &rig.context(),
        "linear",
        McpManagerScope::User,
        Change::SignedIn,
    );
    let theirs = other.snapshot().unwrap();
    assert_eq!(
        theirs.server("linear").unwrap().status,
        McpManagerStatus::Connected
    );
    rig.nothing_leaked("");

    // A working token is never put at risk.
    let error = rig.try_sign_in("linear", Browser::Approves).unwrap_err();
    assert_eq!(detail(&error), json!({ "reason": "alreadyConnected" }));
    assert_eq!(rig.w.requests("mcp_authenticate"), 1);
}

#[test]
fn a_list_that_is_out_of_date_does_not_cost_the_token() {
    let rig = Rig::new(&["linear"]);
    rig.hub.watch(&rig.context());
    rig.hub.settle(&rig.context(), "linear");
    let elsewhere = rig.hub.context(rig.w.spec_in("other", "acc"));
    let first = sign_in::start(
        &rig.hub,
        &elsewhere,
        "linear",
        rig.outside(Browser::Approves),
    );
    rig.connects(&first.unwrap().id);
    assert_eq!(rig.status("linear").0, McpManagerStatus::NeedsSignIn);

    let second = rig.sign_in("linear", Browser::Approves);
    rig.connects(&second.id);
    assert_eq!(
        rig.phases(&second.id),
        [(Phase::Starting, None), (Phase::Connected, None)]
    );
    assert_eq!(rig.w.requests("mcp_authenticate"), 1);
    assert_eq!(rig.next_turn("linear").status, "connected");
}

#[test]
fn declining_or_a_rejected_code_is_a_refusal() {
    let rig = Rig::new(&["linear", "badcode"]);
    let declined = rig.sign_in("linear", Browser::Declines);
    let rejected = rig.sign_in("badcode", Browser::Approves);
    for sign_in in [declined, rejected] {
        rig.ends_as(&sign_in.id, Reason::Refused);
    }
    rig.nothing_is_left();
    assert_eq!(rig.next_turn("linear").status, "needs-auth");
    assert!(rig.told.lock().unwrap().is_empty());
    rig.nothing_leaked("");
}

/// Seen on 2.1.357: while it exchanges the code, the CLI has no sign-in in progress and no failure yet.
#[test]
fn a_code_rejected_after_a_while_is_still_a_refusal() {
    let mut rig = Rig::new(&["linear", "badcode"]);
    rig.w.fake(json!({ "exchangeMs": 1000 }));
    rig.pace.grace = LONG;
    let rejected = rig.sign_in("badcode", Browser::Approves);
    let accepted = rig.sign_in("linear", Browser::Approves);
    rig.ends_as(&rejected.id, Reason::Refused);
    rig.connects(&accepted.id);
    for sign_in in [rejected, accepted] {
        assert!(rig.phases(&sign_in.id).contains(&(Phase::Finishing, None)));
    }
}

#[test]
fn an_old_cli_does_not_say_why_it_stopped() {
    let rig = Rig::new(&["linear"]);
    rig.w.fake(json!({ "oldCodes": true }));
    let sign_in = rig.sign_in("linear", Browser::Declines);
    rig.ends_as(&sign_in.id, Reason::Stopped);
    assert!(rig.phases(&sign_in.id).contains(&(Phase::Finishing, None)));
}

#[test]
fn no_answer_ends_as_a_timeout_whoever_counts_first() {
    // The CLI gives up first, with the code of a refusal: only the time tells them apart.
    let mut rig = Rig::new(&["linear"]);
    rig.w.fake(json!({ "flowMs": 300 }));
    rig.pace.late = Duration::from_millis(200);
    let sign_in = rig.sign_in("linear", Browser::Ignores);
    rig.ends_as(&sign_in.id, Reason::TimedOut);
    rig.nothing_is_left();

    // Francois does.
    rig.w.fake(json!({}));
    rig.pace.total = Duration::from_millis(1500);
    let sign_in = rig.sign_in("linear", Browser::Ignores);
    rig.ends_as(&sign_in.id, Reason::TimedOut);
    rig.nothing_is_left();
    let error = sign_in::open_again(&rig.hub, &sign_in.id).unwrap_err();
    assert_eq!(detail(&error), json!({ "reason": "signInEnded" }));
}

#[test]
fn cancelling_ends_the_process_and_leaves_the_other_sign_in() {
    let rig = Rig::new(&["linear", "figma"]);
    rig.hub.watch(&rig.context());
    let linear = rig.sign_in("linear", Browser::Ignores);
    let figma = rig.sign_in("figma", Browser::Ignores);
    rig.reaches(&linear.id, Phase::Waiting);
    rig.reaches(&figma.id, Phase::Waiting);
    assert_eq!(rig.context().snapshot().unwrap().sign_ins.len(), 2);
    // Asking again for one in progress gives the same one.
    let again = rig.try_sign_in("linear", Browser::Approves).unwrap();
    assert_eq!((again.id, again.phase), (linear.id.clone(), Phase::Waiting));

    let ports = rig.w.recorded("port");
    assert_eq!(ports.iter().filter(|p| rig.listens(p)).count(), 2);
    sign_in::cancel(&rig.hub, &linear.id, McpSignInCancelReason::User);
    rig.ends_as(&linear.id, Reason::Cancelled);
    eventually(|| ports.iter().filter(|p| rig.listens(p)).count() == 1);
    assert_eq!(rig.phases(&figma.id).last(), Some(&(Phase::Waiting, None)));

    let link = {
        let opened = rig.opened.lock().unwrap();
        opened
            .iter()
            .find(|l| l.contains("/figma/"))
            .unwrap()
            .clone()
    };
    browse(link);
    rig.connects(&figma.id);
    // Too late, twice, and for one that never was: each is a success that changes nothing.
    for id in [&figma.id, &linear.id, &"nope".to_string()] {
        sign_in::cancel(&rig.hub, id, McpSignInCancelReason::User);
    }
    rig.connects(&figma.id);
    assert_eq!(rig.next_turn("figma").status, "connected");
    assert_eq!(rig.next_turn("linear").status, "needs-auth");
}

#[test]
fn a_pasted_address_finishes_the_sign_in() {
    let rig = Rig::new(&["linear", "figma"]);
    rig.hub.watch(&rig.context());
    let sign_in = rig.sign_in("linear", Browser::Missing);
    rig.reaches(&sign_in.id, Phase::Waiting); // no browser: the wait goes on (spec §7)
    let link = rig.link();
    let paste = |text: &str| sign_in::finish(&rig.hub, &sign_in.id, &Sensitive::new(text));
    let mut seen = String::new();
    let other = {
        let figma = rig.sign_in("figma", Browser::Ignores);
        rig.reaches(&figma.id, Phase::Waiting);
        landing_page(&rig.link())
    };
    for (text, problem) in [
        ("  ", "required"),
        ("http://localhost/callback?canary=1", "noCode"),
        (other.as_str(), "otherSignIn"),
    ] {
        let error = paste(text).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        assert_eq!(
            detail(&error),
            json!({ "field": "callbackUrl", "problem": problem })
        );
        seen += &format!("{error:?}");
    }
    assert_eq!(
        rig.phases(&sign_in.id).last(),
        Some(&(Phase::Waiting, None))
    );

    let answer = paste(&format!("  {}\n", landing_page(&link))).unwrap();
    assert!(matches!(answer.phase, Phase::Finishing | Phase::Connected));
    rig.connects(&sign_in.id);
    assert!(rig.phases(&sign_in.id).contains(&(Phase::Finishing, None)));
    assert_eq!(rig.next_turn("linear").status, "connected");
    let error = paste(&landing_page(&link)).unwrap_err();
    assert_eq!(detail(&error), json!({ "reason": "signInEnded" }));
    rig.nothing_leaked(&format!("{seen}{answer:?}{error:?}"));
}

#[test]
fn a_pasted_code_that_is_rejected_is_a_refusal() {
    let rig = Rig::new(&["badcode"]);
    let sign_in = rig.sign_in("badcode", Browser::Ignores);
    rig.reaches(&sign_in.id, Phase::Waiting);
    let address = Sensitive::new(landing_page(&rig.link()));
    sign_in::finish(&rig.hub, &sign_in.id, &address).unwrap();
    rig.ends_as(&sign_in.id, Reason::Refused);
}

#[test]
fn the_link_is_opened_again_or_copied_without_leaving_the_core() {
    let rig = Rig::new(&["linear"]);
    let sign_in = rig.sign_in("linear", Browser::Ignores);
    rig.reaches(&sign_in.id, Phase::Waiting);
    let link = rig.link();
    assert!(link.contains("canary-state-") && link.contains('&'));
    sign_in::open_again(&rig.hub, &sign_in.id).unwrap();
    assert_eq!(*rig.opened.lock().unwrap(), [link.clone(), link.clone()]);

    let mut copied = String::new();
    let took = |text: &str| {
        copied = text.into();
        true
    };
    sign_in::copy_link(&rig.hub, &sign_in.id, took).unwrap();
    assert_eq!(copied, link);
    let error = sign_in::copy_link(&rig.hub, &sign_in.id, |_| false).unwrap_err();
    assert_eq!(detail(&error), json!({ "reason": "cliFailed" }));
    let unknown = sign_in::copy_link(&rig.hub, "nope", |_| true).unwrap_err();
    assert_eq!(detail(&unknown), json!({ "reason": "signInEnded" }));
    rig.nothing_leaked(&format!("{error:?}"));
}

#[test]
fn a_link_that_is_not_allowed_is_never_opened() {
    for link in ["http://evil.example/canary", "file:///canary", "canary"] {
        let rig = Rig::new(&["linear"]);
        rig.w.fake(json!({ "authUrl": link }));
        let sign_in = rig.sign_in("linear", Browser::Approves);
        rig.ends_as(&sign_in.id, Reason::LinkBlocked);
        assert!(rig.opened.lock().unwrap().is_empty());
        rig.nothing_is_left();
        rig.nothing_leaked("");
    }
}

#[test]
fn a_server_that_registers_no_app_needs_a_client_id() {
    let rig = Rig::new(&["noreg"]);
    let sign_in = rig.sign_in("noreg", Browser::Approves);
    rig.ends_as(&sign_in.id, Reason::ClientIdRequired);
    assert!(rig.opened.lock().unwrap().is_empty());
}

#[test]
fn a_process_that_dies_stops_the_sign_in_and_another_can_start() {
    let rig = Rig::new(&["linear"]);
    for subtype in ["mcp_authenticate", "mcp_oauth_callback_url"] {
        rig.w.fake(json!({ "exitOn": [subtype] }));
        let sign_in = rig.sign_in("linear", Browser::Ignores);
        rig.ends_as(&sign_in.id, Reason::Stopped);
    }
    rig.w.fake(json!({}));
    let sign_in = rig.sign_in("linear", Browser::Approves);
    rig.connects(&sign_in.id);
}

#[test]
fn quitting_during_the_wait_leaves_no_process() {
    let rig = Rig::new(&["linear", "figma"]);
    rig.hub.watch(&rig.context());
    let sign_ins = ["linear", "figma"].map(|id| rig.sign_in(id, Browser::Ignores));
    for sign_in in &sign_ins {
        rig.reaches(&sign_in.id, Phase::Waiting);
    }
    assert_eq!(rig.w.pids().iter().filter(|p| alive(**p)).count(), 3);
    rig.hub.stop_all();
    // At once, not eventually: the app ends when this returns.
    assert!(rig.w.pids().iter().all(|p| !alive(*p)));
    rig.nothing_is_left();
    for sign_in in &sign_ins {
        rig.ends_as(&sign_in.id, Reason::Stopped);
    }
}

#[test]
fn an_account_that_changes_ends_its_own_sign_ins_only() {
    let rig = Rig::new(&["linear"]);
    let mine = rig.sign_in("linear", Browser::Ignores);
    let theirs = rig.hub.context(rig.w.spec_in("repo", "someone"));
    let theirs =
        sign_in::start(&rig.hub, &theirs, "linear", rig.outside(Browser::Ignores)).unwrap();
    rig.reaches(&mine.id, Phase::Waiting);
    rig.reaches(&theirs.id, Phase::Waiting);
    let started = Instant::now();
    sign_in::account_changed(&rig.hub, "acc");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "it must not block"
    );
    rig.ends_as(&mine.id, Reason::AccountChanged);
    assert_eq!(rig.phases(&theirs.id).last(), Some(&(Phase::Waiting, None)));

    // The page's account picker says it itself.
    sign_in::cancel(&rig.hub, &theirs.id, McpSignInCancelReason::AccountChanged);
    rig.ends_as(&theirs.id, Reason::AccountChanged);
    rig.nothing_is_left();
}

#[test]
fn asking_several_times_at_once_starts_one_sign_in() {
    let rig = Rig::new(&["linear"]);
    let ids: Vec<String> = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| rig.try_sign_in("linear", Browser::Ignores).unwrap().id))
            .collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    assert!(ids.iter().all(|id| *id == ids[0]));
    rig.reaches(&ids[0], Phase::Waiting);
    assert_eq!(rig.w.requests("mcp_authenticate"), 1);
}

#[test]
fn a_cancel_before_the_link_opens_nothing() {
    let rig = Rig::new(&["linear"]);
    rig.hub.watch(&rig.context());
    rig.hub.settle(&rig.context(), "linear");
    rig.w.fake(json!({ "pendingMs": 60000 }));
    let sign_in = rig.sign_in("linear", Browser::Approves);
    let error = sign_in::open_again(&rig.hub, &sign_in.id).unwrap_err();
    assert_eq!(detail(&error), json!({ "reason": "cliFailed" }));
    sign_in::cancel(&rig.hub, &sign_in.id, McpSignInCancelReason::User);
    rig.ends_as(&sign_in.id, Reason::Cancelled);
    eventually(|| rig.w.pids().iter().filter(|p| alive(**p)).count() == 1); // the list's
    assert!(rig.opened.lock().unwrap().is_empty());
    assert_eq!(rig.w.requests("mcp_authenticate"), 0);
}

#[test]
fn a_server_removed_meanwhile_is_not_waited_for() {
    let rig = Rig::new(&["linear", "figma"]);
    rig.hub.watch(&rig.context());
    let sign_in = rig.sign_in("linear", Browser::Ignores);
    rig.reaches(&sign_in.id, Phase::Waiting);
    let mut doc = rig.w.read("config/.claude.json");
    doc["mcpServers"].as_object_mut().unwrap().remove("linear");
    rig.w.set_claude_json(&doc);
    rig.hub.reopen(&rig.context());
    rig.ends_as(&sign_in.id, Reason::Cancelled);
}

#[test]
fn what_cannot_sign_in_says_why() {
    let rig = Rig::new(&["linear"]);
    let error = rig.try_sign_in("nope", Browser::Approves).unwrap_err();
    assert_eq!(detail(&error), json!({ "reason": "serverNotFound" }));
    rig.w.write_text("repo/.mcp.json", "{ nope");
    let error = rig.try_sign_in("linear", Browser::Approves).unwrap_err();
    assert_eq!(detail(&error)["reason"], "unavailable");
    rig.nothing_is_left();
}

#[test]
fn signing_out_goes_back_to_needing_a_sign_in() {
    let rig = Rig::new(&["linear"]);
    rig.hub.watch(&rig.context());
    let sign_in = rig.sign_in("linear", Browser::Approves);
    rig.connects(&sign_in.id);
    eventually(|| rig.status("linear").0 == McpManagerStatus::Connected);

    let after = sign_out(&rig.hub, &rig.context(), "linear").unwrap();
    let server = after.server("linear").unwrap();
    // Not `expired`: the user chose it.
    assert_eq!(
        (server.status, server.auth),
        (McpManagerStatus::NeedsSignIn, McpAuth::SignedOut)
    );
    assert_eq!(rig.next_turn("linear").status, "needs-auth");
    let error = sign_out(&rig.hub, &rig.context(), "linear").unwrap_err();
    assert_eq!(error, McpErrorDetail::NotAllowed.into_error());
    // And back.
    let sign_in = rig.sign_in("linear", Browser::Approves);
    rig.connects(&sign_in.id);
}

/// FR-59: the whole output of a run that signs in, pastes, is refused and fails to open a browser.
#[test]
fn nothing_secret_is_printed() {
    let output = spawn(std::env::current_exe().unwrap())
        .args([
            "--nocapture",
            "--test-threads=1",
            "mcp::sign_in_tests::a_pasted_",
            "mcp::sign_in_tests::declining_",
        ])
        .output()
        .unwrap();
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text += &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success());
    assert!(text.contains("3 passed") && text.contains("could not open the browser"));
    for secret in ["canary", "http://", "authorize", "code_challenge"] {
        assert!(!text.contains(secret), "{secret} was printed");
    }
}

/// The same against the `claude` of this machine, with a disposable home and config, no account and
/// no model call: `cargo test --lib real_claude -- --ignored --nocapture`. Not on macOS, where the
/// CLI keeps its tokens in the login keychain, disposable config or not.
#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "needs Claude Code installed"]
fn the_real_claude_signs_in_the_same_way() {
    let program = crate::process_util::resolve_program("claude").expect("claude on the PATH");
    let mut rig = Rig::with_claude(
        &["linear", "figma", "badcode", "noreg"],
        move |dir, launch| {
            let home = dir.join("home");
            std::fs::create_dir_all(&home).unwrap();
            spawn(&program)
                .args(launch.args())
                .scrubbed_env(None)
                .env("HOME", &home)
                .env("USERPROFILE", &home)
                .env("HOMEDRIVE", "")
                .env("HOMEPATH", &home)
                .env("APPDATA", &home)
                .env("LOCALAPPDATA", &home)
                .env("DISABLE_AUTOUPDATER", "1")
                .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        },
    );
    rig.pace = Pace {
        status_every: Duration::from_millis(500),
        probe_every: Duration::from_secs(1),
        ..Pace::default()
    };
    rig.hub.watch(&rig.context());

    let sign_in = rig.sign_in("linear", Browser::Approves);
    rig.connects(&sign_in.id);
    // The token went to the disposable config. Only its presence is checked.
    assert!(rig.w.path("config/.credentials.json").is_file());
    let turn = rig.next_turn("linear");
    assert_eq!((turn.status.as_str(), turn.tools.len()), ("connected", 1));
    eventually(|| rig.status("linear") == (McpManagerStatus::Connected, McpAuth::SignedIn));

    let pasted = rig.sign_in("figma", Browser::Ignores);
    rig.reaches(&pasted.id, Phase::Waiting);
    let page = landing_page(&rig.link());
    let paste = |text: &str| sign_in::finish(&rig.hub, &pasted.id, &Sensitive::new(text));
    let problem = |text: &str| detail(&paste(text).unwrap_err())["problem"].clone();
    assert_eq!(problem("http://localhost/callback"), "noCode");
    assert_eq!(
        problem("http://localhost/callback?code=a&state=b"),
        "otherSignIn"
    );
    paste(&page).unwrap();
    rig.connects(&pasted.id);
    assert_eq!(rig.next_turn("figma").status, "connected");

    let refused = rig.sign_in("badcode", Browser::Approves);
    rig.ends_as(&refused.id, Reason::Refused);
    let declined = rig.sign_in("badcode", Browser::Declines);
    rig.ends_as(&declined.id, Reason::Refused);
    let unregistered = rig.sign_in("noreg", Browser::Approves);
    rig.ends_as(&unregistered.id, Reason::ClientIdRequired);
    let cancelled = rig.sign_in("badcode", Browser::Ignores);
    rig.reaches(&cancelled.id, Phase::Waiting);
    sign_in::cancel(&rig.hub, &cancelled.id, McpSignInCancelReason::User);
    rig.ends_as(&cancelled.id, Reason::Cancelled);

    let after = sign_out(&rig.hub, &rig.context(), "linear").unwrap();
    let server = after.server("linear").unwrap();
    assert_eq!(
        (server.status, server.auth),
        (McpManagerStatus::NeedsSignIn, McpAuth::SignedOut)
    );
    assert_eq!(rig.next_turn("linear").status, "needs-auth");
}
