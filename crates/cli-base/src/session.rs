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
use crate::token::{Source, Token};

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
            .map_err(|e| e.masked(self.app.token_prefix))
            .map_err(|e| match e.exit {
                Exit::Token => e.or_hint(|| self.new_token_hint()),
                _ => e,
            })
    }

    /// The token for the server of this run: the variable, else the
    /// keychain. The variable counts only for the default server and for the
    /// server of the variable.
    ///
    /// # Errors
    /// `keychain_error` (exit 1) when the keychain cannot be read, and
    /// `invalid_token` (exit 3) for a text that is not a token.
    pub fn token(&self) -> Result<Option<Token>, CliError> {
        let (text, source) = match self.variable_token() {
            Some(text) if self.server.trusted => (text, Source::Variable),
            _ => match self.machine.tokens.load(self.server()) {
                Ok(Some(text)) => (text, Source::Keychain),
                Ok(None) => return Ok(None),
                Err(e) => return Err(self.keychain_hint(e)),
            },
        };
        Token::parse(&text, self.app.token_prefix, source)
            .map(Some)
            .ok_or_else(|| {
                let place = match source {
                    Source::Variable => self.app.token_variable,
                    Source::Keychain => "the keychain",
                };
                let message = format!(
                    "The text in {place} is not a token: a token starts with {}",
                    self.app.token_prefix
                );
                CliError::new(Exit::Token, "invalid_token", message).hint(self.new_token_hint())
            })
    }

    /// The text of the token variable, for every server.
    pub(crate) fn variable_token(&self) -> Option<String> {
        self.machine.variable(self.app.token_variable)
    }

    /// The token variable is set, and this server must not get it.
    pub(crate) fn variable_is_held_back(&self) -> bool {
        !self.server.trusted && self.variable_token().is_some()
    }

    fn token_for(&self, needed: bool) -> Result<Option<Token>, CliError> {
        if !needed {
            return Ok(None);
        }
        self.token()?.map(Some).ok_or_else(|| self.no_token())
    }

    /// `no_token`, exit 3.
    pub(crate) fn no_token(&self) -> CliError {
        let app = &self.app;
        let mut message = format!("There is no token for {}", self.server());
        if self.variable_is_held_back() {
            message.push_str(&format!(
                ". {} is only for the default server and for the server in {}",
                app.token_variable, app.server_variable
            ));
        }
        CliError::new(Exit::Token, "no_token", message).hint(self.new_token_hint())
    }

    /// Where to make a token, and the command that saves it.
    pub(crate) fn new_token_hint(&self) -> String {
        format!(
            "Make a token at {}, then run: {}",
            self.token_page(),
            self.command("login")
        )
    }

    /// The address of the page where a person makes a token.
    pub(crate) fn token_page(&self) -> String {
        format!("{}{}", self.server(), self.app.token_page)
    }

    /// The way without a keychain, on an error of the keychain.
    pub(crate) fn keychain_hint(&self, error: CliError) -> CliError {
        error.or_hint(|| {
            format!(
                "On a machine with no keychain, set the variable {}",
                self.app.token_variable
            )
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
