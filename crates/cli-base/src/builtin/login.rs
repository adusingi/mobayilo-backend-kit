//! `login` and `logout`: the token in the keychain.

use clap::{Arg, ArgAction, ArgMatches};
use serde_json::json;

use super::probe;
use crate::app::App;
use crate::entry::Entry;
use crate::error::CliError;
use crate::session::Session;
use crate::token::{Source, Token};

/// The command `login`.
pub(super) fn login(app: &App) -> Entry {
    let name = app.name;
    Entry::new("login", "Save a token in the keychain", run_login)
        .details(format!(
            "Make the token at {}{}. The command asks for it and does not show it, or reads it \
             from the standard input with --with-token (in a terminal it asks). A token is never a flag: other programs \
             can see flags, and the shell keeps them.\n\n\
             The keychain keeps one token for each server.",
            app.server.trim_end_matches('/'),
            app.token_page
        ))
        .arg(
            Arg::new("with-token")
                .long("with-token")
                .action(ArgAction::SetTrue)
                .help("Read the token from the standard input"),
        )
        // It overwrites the token that was saved for this server.
        .removes()
        .needs_token(false)
        .output(json!({ "type": "object", "properties": {
            "server": { "type": "string" },
            "saved": { "type": "boolean" },
            "token": { "type": "string" },
            "info": {},
        } }))
        .example(format!("{name} login"))
        .example(format!("{name} login --with-token < token.txt"))
}

/// The command `logout`.
pub(super) fn logout(app: &App) -> Entry {
    Entry::new(
        "logout",
        "Remove the token from the keychain",
        |session, _| run_logout(session),
    )
    .details(format!(
        "The token still works after this. To end it, delete it at {}{}.",
        app.server.trim_end_matches('/'),
        app.token_page
    ))
    .removes()
    .needs_token(false)
    .output(json!({ "type": "object", "properties": {
        "server": { "type": "string" },
        "removed": { "type": "boolean" },
    } }))
    .example(format!("{} logout", app.name))
}

fn run_login(session: &Session, matches: &ArgMatches) -> Result<(), CliError> {
    let app = session.app();
    // A terminal would show the token and wait with no word, so there the
    // question comes also with the flag.
    let text = if matches.get_flag("with-token") && !session.machine().stdin_terminal {
        session.machine().read_line()?
    } else {
        ask(session)?
    };
    let token = Token::parse(&text, app.token_prefix, Source::Keychain).ok_or_else(|| {
        CliError::usage(format!(
            "This is not a token: a token starts with {}",
            app.token_prefix
        ))
        .hint(format!(
            "Copy the whole token from {}, then run: {}",
            session.token_page(),
            session.command("login")
        ))
    })?;
    let info = match app.token_route {
        Some(route) => Some(probe::describe_token(session, route, &token)?),
        None => None,
    };
    let server = session.server();
    session
        .machine()
        .tokens
        .store(server, token.secret())
        .map_err(|e| session.keychain_hint(e))?;
    let mut text = format!("Saved the token {token} for {server} in the keychain");
    text.push_str(&probe::info_lines(info.as_ref()));
    session.output().value(
        &json!({ "server": server, "saved": true, "token": token.to_string(), "info": info }),
        &text,
    )?;
    if session.variable_token().is_some() && !session.variable_is_held_back() {
        session.output().note(&format!(
            "The variable {} is set, and it is used before the keychain",
            app.token_variable
        ));
    }
    Ok(())
}

/// The token from the hidden question.
fn ask(session: &Session) -> Result<String, CliError> {
    if !session.can_ask() {
        return Err(
            CliError::usage("There is no token, and no question can be asked here").hint(format!(
                "Run: {} --with-token < token.txt",
                session.command("login")
            )),
        );
    }
    let question = format!("Token from {} (not shown): ", session.token_page());
    (session.machine().hidden)(&question)
        .map(|text| text.trim().to_owned())
        .map_err(|e| CliError::local("input_error", format!("Cannot read the token: {e}")))
}

fn run_logout(session: &Session) -> Result<(), CliError> {
    let server = session.server();
    let removed = session
        .machine()
        .tokens
        .remove(server)
        .map_err(|e| session.keychain_hint(e))?;
    let text = if removed {
        format!("Removed the token for {server} from the keychain")
    } else {
        format!("There was no token for {server} in the keychain")
    };
    session
        .output()
        .value(&json!({ "server": server, "removed": removed }), &text)?;
    if removed {
        session.output().note(&format!(
            "The token still works. To end it, delete it at {}",
            session.token_page()
        ));
    }
    Ok(())
}
