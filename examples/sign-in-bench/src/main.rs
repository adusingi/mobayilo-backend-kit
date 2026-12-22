//! Times the pure crate work of each sign-in route of `examples/worker-starter`:
//! everything the Worker computes, without D1, `fetch` or the runtime.
//!
//! Run natively: `cargo run --release -p sign-in-bench`. Run as Wasm on V8
//! (the engine of Workers): see `examples/worker-starter/README.md`,
//! "Measurements". Each route is run `ROUNDS` times; the median and the
//! slowest round of 1 000 calls are printed in microseconds per call.

use mail_delivery::{Deployment, MailTransport, Message};
use passwordless_auth::sql::{self, LinkConfirmation, SendSubject, SessionRotation, Value};
use passwordless_auth::{
    ChallengeKeys, ChallengePolicy, ReservedRow, SendDecision, SendLimits, SessionLifetime,
    Verdict, evaluate, issue, session_digest, set_cookie,
};
use passwordless_email::{Branding, SignIn};
use std::hint::black_box;
use std::time::{Duration, Instant};

const ROUNDS: usize = 15;
const CALLS: u32 = 1_000;
const APP: &str = "bench";
const NOW: i64 = 1_800_000_000;
const ADDRESS: &str = "reader@example.com";
const ORIGIN: &str = "https://example.com";

fn keys() -> ChallengeKeys {
    ChallengeKeys::new(&[7; 32]).unwrap_or_else(|_| unreachable!("a 32-byte key is valid"))
}

fn mail() -> MailTransport {
    let var = |name: &str| match name {
        "MAILPIT_ENABLED" => Some("true".to_owned()),
        "MAILPIT_URL" => Some("http://127.0.0.1:8025".to_owned()),
        "EMAIL_FROM" => Some("noreply@example.com".to_owned()),
        _ => None,
    };
    MailTransport::from_vars(var, APP, Deployment::Development)
        .unwrap_or_else(|_| unreachable!("the settings are valid"))
}

/// The marker that a reservation statement binds (its last integer).
fn marker(statement: &sql::Statement<'_>) -> i64 {
    statement
        .params()
        .iter()
        .rev()
        .find_map(|value| match value {
            Value::Integer(n) => Some(*n),
            _ => None,
        })
        .unwrap_or_default()
}

/// The redeem batch and the session cookie, as the Worker builds them.
fn redeem(proposal: passwordless_auth::ConsumeProposal) -> usize {
    let token = "ab".repeat(32);
    let digest = session_digest(&token);
    let lifetime = SessionLifetime::new(Duration::from_secs(30 * 86_400))
        .unwrap_or_else(|_| unreachable!("30 days is valid"));
    let rotation = SessionRotation {
        new_token_digest: &digest,
        new_csrf_state: &[3; 32],
        lifetime,
    };
    let batch = sql::redeem(proposal, &rotation);
    batch.statements().len() + set_cookie("__Host-session", &token, 86_400).len()
}

/// `POST /sign-in`: keys, issue batch, decision, email, mail request.
fn sign_in(transport: &MailTransport) -> usize {
    let keys = keys();
    let Ok(new) = issue(
        &keys,
        ChallengePolicy::default(),
        APP,
        ADDRESS,
        "sign-in",
        NOW,
    ) else {
        return 0;
    };
    let address = keys.limit_subject(APP, "address", ADDRESS);
    let client = keys.limit_subject(APP, "client", "client:192.0.2.1");
    let network = keys.limit_subject(APP, "network", "network:192.0.2.1");
    let subject = SendSubject {
        limits: SendLimits::default(),
        address_digest: &address,
        client_digest: &client,
        network_digest: &network,
    };
    let statements = sql::issue(new.record(), &subject, None).len();
    let SendDecision::Send(delivery) = new.decide::<()>(Ok(&[1])) else {
        return 0;
    };
    let link = format!(
        "{ORIGIN}/sign-in/link?id={}&token={}",
        delivery.record().identifier(),
        delivery.secrets().link_token()
    );
    let Ok(email) = passwordless_email::render(SignIn {
        brand: Branding {
            name: "Bench",
            accent: "1f5fbf",
        },
        origin: ORIGIN,
        url: &link,
        code: delivery.secrets().code().unwrap_or("000000"),
        expires_seconds: 600,
    }) else {
        return 0;
    };
    let id = format!("sign-in:{}", delivery.record().identifier());
    let Ok(message) = Message::new(id, ADDRESS, email.subject, email.text, Some(email.html)) else {
        return 0;
    };
    let Ok(request) = transport.prepare(&message) else {
        return 0;
    };
    let outcome = request.classify(200, None, br#"{"ID":"abc123"}"#);
    statements
        + delivery.pending_cookie().len()
        + request.body().len()
        + format!("{outcome:?}").len()
}

/// A real code challenge: the code, the pending digest, the id and the digest.
struct CodeSetup {
    code: String,
    pending: [u8; 32],
    identifier: String,
    digest: Vec<u8>,
}

fn code_setup() -> CodeSetup {
    let new = issue(
        &keys(),
        ChallengePolicy::default(),
        APP,
        ADDRESS,
        "sign-in",
        NOW,
    );
    let Ok(new) = new else {
        unreachable!("issue works")
    };
    let digest = new.record().code_digest().to_vec();
    let identifier = new.record().identifier().to_owned();
    let SendDecision::Send(delivery) = new.decide::<()>(Ok(&[1])) else {
        unreachable!("a send")
    };
    CodeSetup {
        code: delivery.secrets().code().unwrap_or_default().to_owned(),
        pending: session_digest(delivery.pending().token()),
        identifier,
        digest,
    }
}

/// `POST /sign-in/code` with the right code: keys, reserve, compare, redeem.
fn code(setup: &CodeSetup) -> usize {
    let keys = keys();
    let Ok(reserve) = sql::reserve_code(APP, "sign-in", &setup.pending, &setup.code, NOW) else {
        return 0;
    };
    let row = ReservedRow {
        identifier: setup.identifier.clone(),
        principal: ADDRESS.to_owned(),
        digest: setup.digest.clone(),
        expires_at: NOW + 600,
        attempts: 1,
        attempt_limit: 5,
        reservation: marker(reserve.statement()),
    };
    let Ok(reservation) = reserve.reserved(row) else {
        return 0;
    };
    match evaluate(&keys, reservation, NOW + 1) {
        Verdict::Proven(proposal) => redeem(proposal),
        Verdict::Refused => 0,
    }
}

/// `GET /sign-in/link`: open the confirm page and its cookie.
fn confirm_page() -> usize {
    let id = "0f0f0f0f-0f0f-4f0f-8f0f-0f0f0f0f0f0f";
    let query = format!("id={id}&token={}", "ab".repeat(32));
    let Ok(page) = sql::open_confirm(APP, "sign-in", "GET", &query, NOW) else {
        return 0;
    };
    page.statement().params().len() + page.set_cookie(NOW + 600).len()
}

/// `POST /sign-in/link` with the right link: keys, parse, reserve, compare, redeem.
fn confirm_post(setup: &(String, String, Vec<u8>)) -> usize {
    let keys = keys();
    let (cookie, body, digest) = setup;
    let Ok(confirmation) = LinkConfirmation::from_post("POST", Some(cookie), body) else {
        return 0;
    };
    let Ok(reserve) = sql::reserve_link(APP, "sign-in", &confirmation, NOW) else {
        return 0;
    };
    let identifier = body
        .split('&')
        .next()
        .unwrap_or_default()
        .trim_start_matches("id=");
    let row = ReservedRow {
        identifier: identifier.to_owned(),
        principal: ADDRESS.to_owned(),
        digest: digest.clone(),
        expires_at: NOW + 600,
        attempts: 1,
        attempt_limit: 5,
        reservation: marker(reserve.statement()),
    };
    let Ok(reservation) = reserve.reserved(row) else {
        return 0;
    };
    match evaluate(&keys, reservation, NOW + 1) {
        Verdict::Proven(proposal) => redeem(proposal),
        Verdict::Refused => 0,
    }
}

/// A real link confirmation: the cookie, the form body and the stored digest.
fn link_setup() -> (String, String, Vec<u8>) {
    let keys = keys();
    let new = issue(
        &keys,
        ChallengePolicy::default(),
        APP,
        ADDRESS,
        "sign-in",
        NOW,
    );
    let Ok(new) = new else {
        unreachable!("issue works")
    };
    let digest = new.record().link_digest().to_vec();
    let SendDecision::Send(delivery) = new.decide::<()>(Ok(&[1])) else {
        unreachable!("a send")
    };
    let id = delivery.record().identifier().to_owned();
    let token = delivery.secrets().link_token().to_owned();
    let query = format!("id={id}&token={token}");
    let Ok(page) = sql::open_confirm(APP, "sign-in", "GET", &query, NOW) else {
        unreachable!("the link is valid")
    };
    let cookie = page.set_cookie(NOW + 600);
    let cookie = cookie.split(';').next().unwrap_or_default().to_owned();
    let principal = ADDRESS.replace('@', "%40");
    let body = format!(
        "id={id}&token={token}&principal={principal}&nonce={}",
        page.nonce()
    );
    (cookie, body, digest)
}

/// `GET /account`: the session digest and the statement.
fn account() -> usize {
    let digest = session_digest(&"cd".repeat(32));
    sql::select_signed_in_session(APP, &digest, NOW)
        .params()
        .len()
}

fn time(name: &str, mut work: impl FnMut() -> usize) {
    let mut rounds: Vec<Duration> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..CALLS {
                if black_box(work()) == 0 {
                    unreachable!("{name}: the work failed");
                }
            }
            start.elapsed() / CALLS
        })
        .collect();
    rounds.sort();
    let micros = |d: Duration| d.as_secs_f64() * 1e6;
    println!(
        "{name:<24} median {:>7.1} µs   slowest round {:>7.1} µs",
        micros(rounds[ROUNDS / 2]),
        micros(rounds[ROUNDS - 1])
    );
}

fn main() {
    let transport = mail();
    let link = link_setup();
    let code_challenge = code_setup();
    time("keys per request", || {
        usize::from(ChallengeKeys::new(&[7; 32]).is_ok())
    });
    time("POST /sign-in", || sign_in(&transport));
    time("POST /sign-in/code", || code(&code_challenge));
    time("GET /sign-in/link", confirm_page);
    time("POST /sign-in/link", || confirm_post(&link));
    time("GET /account", account);
}
