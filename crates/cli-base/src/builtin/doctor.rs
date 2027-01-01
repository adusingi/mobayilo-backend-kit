//! `doctor`: the checks, with a command to repair each failure.

use serde_json::{Value, json};

use super::probe::Probe;
use crate::app::App;
use crate::entry::Entry;
use crate::error::CliError;
use crate::session::Session;
use crate::token::Source;

/// The command `doctor`.
pub(super) fn entry(app: &App) -> Entry {
    Entry::new(
        "doctor",
        "Check the server, the keychain and the token",
        |session, _| run(session),
    )
    .details(
        "Each check that fails shows how to repair it. The exit code is the one of the first \
         failure. \"unknown\" (null with --json): nobody checked it, and that is no failure.",
    )
    .reads()
    .needs_token(false)
    .output(json!({ "type": "object", "properties": {
        "ok": { "type": ["boolean", "null"] },
        "checks": { "type": "array", "items": { "type": "object", "properties": {
            "check": { "type": "string" },
            "ok": { "type": ["boolean", "null"] },
            "message": { "type": "string" },
            "repair": { "type": ["string", "null"] },
        } } },
    } }))
    .example(format!("{} doctor", app.name))
    .example(format!("{} doctor --json", app.name))
}

/// One check: what was found, or the error with its repair as the hint.
struct Check {
    name: &'static str,
    /// The check could look at it. `false`: the result says only what is there.
    done: bool,
    result: Result<String, CliError>,
}

impl Check {
    /// `None`: nobody knows.
    const fn ok(&self) -> Option<bool> {
        match (&self.result, self.done) {
            (Err(_), _) => Some(false),
            (Ok(_), true) => Some(true),
            (Ok(_), false) => None,
        }
    }
}

fn run(session: &Session) -> Result<(), CliError> {
    let checks = checks(session);
    let mut lines = Vec::new();
    let mut data = Vec::new();
    for check in &checks {
        let Check { name, result, .. } = check;
        let repair = result.as_ref().err().and_then(|e| e.hint.as_deref());
        let (word, message) = match result {
            Ok(message) if check.done => ("ok", message),
            Ok(message) => ("unknown", message),
            Err(e) => ("failed", &e.message),
        };
        lines.push(format!("{word:<8}{name}: {}", crate::plain::line(message)));
        if let Some(repair) = repair {
            lines.push(format!("{:<8}repair: {}", "", crate::plain::line(repair)));
        }
        data.push(json!({
            "check": name, "ok": check.ok(), "message": message, "repair": repair,
        }));
    }
    let failed = checks.iter().filter(|c| c.result.is_err()).count();
    let ok = match failed {
        0 => checks.iter().all(|c| c.done).then_some(true),
        _ => Some(false),
    };
    session.output().value(
        &json!({ "ok": ok, "checks": Value::Array(data) }),
        &lines.join("\n"),
    )?;
    match checks.into_iter().find_map(|check| check.result.err()) {
        None => Ok(()),
        Some(first) => Err(CliError {
            message: format!("{failed} of the checks failed. {}", first.message),
            ..first
        }),
    }
}

fn checks(session: &Session) -> Vec<Check> {
    let app = session.app();
    let probe = Probe::take(session);
    let state = probe.token_state();
    let server = Check {
        name: "server",
        done: true,
        result: probe
            .reachable
            .map(|()| format!("{} answers", session.server())),
    };
    let unreachable = server.result.is_err();
    let keychain = match &probe.token {
        Ok(Some(token)) if token.source() == Source::Variable => {
            Ok(format!("not used, {} is set", app.token_variable))
        }
        Err(e) if e.code == "keychain_error" => Err(e.clone()),
        _ => Ok("it can be read".to_owned()),
    };
    let token = match (probe.token, probe.info) {
        // The check of the keychain already says it.
        (Err(e), _) if e.code == "keychain_error" => None,
        (Err(e), _) => Some(Err(e)),
        (Ok(None), _) => Some(Err(session.no_token())),
        // The check of the server already says it.
        (Ok(Some(_)), Some(Err(_))) if unreachable => None,
        (Ok(Some(_)), Some(Err(e))) => Some(Err(e)),
        (Ok(Some(token)), _) => Some(Ok(format!("{token} {state}"))),
    };
    let mut checks = vec![
        server,
        Check {
            name: "keychain",
            done: true,
            result: keychain,
        },
    ];
    checks.extend(token.map(|result| Check {
        name: "token",
        done: app.token_route.is_some(),
        result,
    }));
    checks
}
