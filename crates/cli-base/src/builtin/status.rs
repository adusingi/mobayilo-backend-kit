//! `status`: the facts, with no judgement.

use serde_json::json;

use super::probe::{Probe, info_lines};
use crate::app::App;
use crate::entry::Entry;
use crate::error::CliError;
use crate::session::Session;
use crate::token::Source;

/// The command `status`.
pub(super) fn entry(app: &App) -> Entry {
    Entry::new("status", "Show the server and the token", |session, _| {
        run(session)
    })
    .details(
        "Exit code 3: the server refused the token. Exit code 7: the server cannot be reached. \
         No token is not an error here.",
    )
    .reads()
    .needs_token(false)
    .output(json!({ "type": "object", "properties": {
        "name": { "type": "string" },
        "version": { "type": "string" },
        "server": { "type": "string" },
        "server_from": { "enum": ["flag", "variable", "default"] },
        "reachable": { "type": "boolean" },
        "token": { "type": ["string", "null"] },
        "token_from": { "enum": ["variable", "keychain", null] },
        "token_state": { "enum": [
            "none", "accepted", "refused", "no permission", "not valid", "not checked",
        ] },
        "info": {},
    } }))
    .example(format!("{} status", app.name))
    .example(format!("{} status --json", app.name))
}

fn run(session: &Session) -> Result<(), CliError> {
    let app = session.app();
    let probe = Probe::take(session);
    let state = probe.token_state();
    let token = probe.token.as_ref().ok().and_then(Option::as_ref);
    let info = probe.info.as_ref().and_then(|info| info.as_ref().ok());
    let reachable = probe.reachable.is_ok();

    let data = json!({
        "name": app.name,
        "version": app.version,
        "server": session.server(),
        "server_from": session.server_origin().as_str(),
        "reachable": reachable,
        "token": token.map(ToString::to_string),
        "token_from": token.map(|t| t.source().as_str()),
        "token_state": state,
        "info": info,
    });
    let place = token.map_or_else(String::new, |token| {
        let place = match token.source() {
            Source::Variable => app.token_variable,
            Source::Keychain => "the keychain",
        };
        format!("{token} from {place}, ")
    });
    let text = format!(
        "program: {} {}\nserver: {} ({}, {})\ntoken: {place}{state}{}",
        app.name,
        app.version,
        session.server(),
        session.server_origin().as_str(),
        if reachable {
            "reachable"
        } else {
            "not reachable"
        },
        info_lines(info)
    );
    session.output().value(&data, &text)?;
    if session.variable_is_held_back() {
        session.output().note(&format!(
            "{} is set, but this server does not get it",
            app.token_variable
        ));
    }
    probe.reachable?;
    match (probe.token, probe.info) {
        (Err(e), _) | (_, Some(Err(e))) => Err(e),
        (Ok(None), _) => {
            session.output().note(&format!(
                "To save a token, run: {}",
                session.command("login")
            ));
            Ok(())
        }
        _ => Ok(()),
    }
}
