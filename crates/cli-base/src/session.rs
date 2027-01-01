//! One run of a program: what the function of a command works with.

use std::rc::Rc;

use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use crate::app::App;
use crate::client::{ApiCall, Client, SURFACE};
use crate::error::{CliError, Exit};
use crate::machine::Machine;
use crate::output::Output;
use crate::server::{Origin, Server};
use crate::token::Token;

/// One run of a program. The function of a command gets it: it calls the
/// server, asks questions and prints.
pub struct Session {
    app: App,
    machine: Rc<Machine>,
    output: Rc<Output>,
    server: Server,
    no_input: bool,
}

impl Session {
    pub(crate) fn new(
        app: App,
        machine: Rc<Machine>,
        output: Rc<Output>,
        flag: Option<&str>,
        no_input: bool,
    ) -> Result<Self, CliError> {
        let variable = machine.variable(app.server_variable);
        Ok(Self {
            server: Server::choose(&app, flag, variable.as_deref())?,
            app,
            machine,
            output,
            no_input,
        })
    }

    /// The program.
    #[must_use]
    pub const fn app(&self) -> &App {
        &self.app
    }

    /// The outputs.
    #[must_use]
    pub fn output(&self) -> &Output {
        &self.output
    }

    /// The address of the server, with no slash at the end.
    #[must_use]
    pub fn server(&self) -> &str {
        &self.server.address
    }

    pub(crate) const fn server_origin(&self) -> Origin {
        self.server.origin
    }

    pub(crate) const fn server_is_trusted(&self) -> bool {
        self.server.trusted
    }

    pub(crate) fn machine(&self) -> &Machine {
        &self.machine
    }

    /// A command of this program for a hint, for example `files login`. It
    /// keeps the `--server` flag of this run.
    #[must_use]
    pub fn command(&self, words: &str) -> String {
        match self.server.origin {
            Origin::Flag => format!("{} --server {} {words}", self.app.name, self.server()),
            _ => format!("{} {words}", self.app.name),
        }
    }

    /// Calls the server and gives the `data` of its answer as it came. The
    /// token goes with the call only when `needs_token` is true.
    ///
    /// # Errors
    /// `no_token` (exit 3) before any call when a token is needed and there
    /// is none; the refusal of the server; `network_error` (exit 7).
    pub fn call(&self, call: &ApiCall, needs_token: bool) -> Result<Box<RawValue>, CliError> {
        let token = self.token_for(needs_token)?;
        self.send(call, token.as_ref())
    }

    /// Shows the request of `call` and sends nothing, for `--dry-run`. A
    /// missing token is shown, and is not an error.
    ///
    /// # Errors
    /// When the token cannot be read or the output cannot be written.
    pub fn dry_run(&self, call: &ApiCall, needs_token: bool) -> Result<(), CliError> {
        let token = if needs_token { self.token()? } else { None };
        let client = Client::new(&self.app, self.server(), &self.machine)?;
        let url = client.url(&call.target)?;
        let auth = match (&token, needs_token) {
            (Some(token), _) => Some(format!("Bearer {token}")),
            (None, true) => Some(format!("none. Run: {}", self.command("login"))),
            (None, false) => None,
        };
        let mut headers = Map::from_iter([(SURFACE.0.to_owned(), Value::from(SURFACE.1))]);
        if let Some(auth) = &auth {
            headers.insert("Authorization".to_owned(), auth.as_str().into());
        }
        let body = call.body.as_deref();
        let data = json!({
            "dry_run": true,
            "method": call.method,
            "url": url.as_str(),
            "headers": headers,
            "body": body.map(|b| serde_json::from_str(b).unwrap_or_else(|_| Value::from(b))),
        });
        let mut text = format!("{} {url}", call.method);
        if let Some(auth) = auth {
            text.push_str(&format!("\nAuthorization: {auth}"));
        }
        if let Some(body) = body {
            text.push_str(&format!("\n\n{body}"));
        }
        self.output.value(&data, &text)?;
        self.output.note("Nothing was sent");
        Ok(())
    }

    /// Sends `call` with this token. A token that the server sends back in an
    /// error is masked here, so that no command can print it.
    pub(crate) fn send(
        &self,
        call: &ApiCall,
        token: Option<&Token>,
    ) -> Result<Box<RawValue>, CliError> {
        Client::new(&self.app, self.server(), &self.machine)?
            .call(call, token, &self.output)
            .map_err(|e| e.safe(self.app.token_prefix))
            .map_err(|e| match e.exit {
                Exit::Token => {
                    let need = e.permission.clone();
                    let source = token.map(Token::source);
                    e.or_hint(|| self.repair(source, need.as_deref()))
                }
                _ => e,
            })
    }

    /// A question may be asked: both ends are a terminal, and `--no-input` is
    /// not there.
    pub(crate) fn can_ask(&self) -> bool {
        !self.no_input && self.machine.stdin_terminal && self.machine.stderr.terminal
    }

    /// Asks a yes/no question before a dangerous change. The default is no.
    /// `yes` is the value of the `--yes` flag of the command: with it there is
    /// no question.
    ///
    /// # Errors
    /// `usage_error` (exit 2), which names `--yes`, when no question can be
    /// asked; `cancelled` (exit 1) for every answer that is not yes.
    pub fn confirm(&self, question: &str, yes: bool) -> Result<(), CliError> {
        if yes {
            return Ok(());
        }
        let question = crate::plain::line(question);
        if !self.can_ask() {
            return Err(
                CliError::usage(format!("This command needs an answer: {question}"))
                    .hint("Run the same command again with --yes"),
            );
        }
        self.machine
            .stderr
            .write(&format!("{question} [y/N] "))
            .map_err(|e| CliError::local("output_error", format!("Cannot ask: {e}")))?;
        let answer = self.machine.read_line()?.to_lowercase();
        if matches!(answer.as_str(), "y" | "yes") {
            return Ok(());
        }
        Err(
            CliError::local("cancelled", "Cancelled: nothing was changed")
                .hint("To answer yes without a question, add --yes"),
        )
    }
}
