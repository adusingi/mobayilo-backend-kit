//! The token of a run: where it comes from, and how to repair it.

use crate::error::{CliError, Exit};
use crate::session::Session;
use crate::token::{Source, Token};

impl Session {
    /// The token for the server of this run: the variable, else the
    /// keychain. The variable counts only for the default server and for the
    /// server of the variable.
    ///
    /// # Errors
    /// `keychain_error` (exit 1) when the keychain cannot be read, and
    /// `invalid_token` (exit 3) for a text that is not a token.
    pub fn token(&self) -> Result<Option<Token>, CliError> {
        let (text, source) = match self.variable_token() {
            Some(text) if self.server_is_trusted() => (text, Source::Variable),
            _ => match self.machine().tokens.load(self.server()) {
                Ok(Some(text)) => (text, Source::Keychain),
                Ok(None) => return Ok(None),
                Err(e) => return Err(self.keychain_hint(e)),
            },
        };
        Token::parse(&text, self.app().token_prefix, source)
            .map(Some)
            .ok_or_else(|| {
                let place = match source {
                    Source::Variable => self.app().token_variable,
                    Source::Keychain => "the keychain",
                };
                let message = format!(
                    "The text in {place} is not a token: a token starts with {}",
                    self.app().token_prefix
                );
                CliError::new(Exit::Token, "invalid_token", message)
                    .hint(self.repair(Some(source), None))
            })
    }

    /// Checks that there is a token, and calls nobody. Call it before
    /// [`confirm`](Self::confirm): a yes of the person must not end in "no
    /// token".
    ///
    /// # Errors
    /// `no_token` (exit 3), and the errors of [`token`](Self::token).
    pub fn require_token(&self) -> Result<(), CliError> {
        self.token_for(true).map(drop)
    }

    /// The text of the token variable, for every server.
    pub(crate) fn variable_token(&self) -> Option<String> {
        self.machine().variable(self.app().token_variable)
    }

    /// The token variable is set, and this server must not get it.
    pub(crate) fn variable_is_held_back(&self) -> bool {
        !self.server_is_trusted() && self.variable_token().is_some()
    }

    pub(crate) fn token_for(&self, needed: bool) -> Result<Option<Token>, CliError> {
        if !needed {
            return Ok(None);
        }
        self.token()?.map(Some).ok_or_else(|| self.no_token())
    }

    /// `no_token`, exit 3.
    pub(crate) fn no_token(&self) -> CliError {
        let app = self.app();
        let mut message = format!("There is no token for {}", self.server());
        if self.variable_is_held_back() {
            message.push_str(&format!(
                ". {} is only for the default server and for the server in {}",
                app.token_variable, app.server_variable
            ));
        }
        CliError::new(Exit::Token, "no_token", message).hint(self.repair(None, None))
    }

    /// How to get a good token to the place where the program reads it: a
    /// `login` changes nothing when the variable is used before the keychain.
    /// `permission` is the one that a good token does not have.
    pub(crate) fn repair(&self, source: Option<Source>, permission: Option<&str>) -> String {
        let page = self.token_page();
        let make = match permission {
            None => format!("Make a token at {page}"),
            Some("") => format!(
                "The token does not have the permission for this. Make a token that has it at {page}"
            ),
            Some(name) => format!(
                "The token needs the permission \"{name}\". Make a token that has it at {page}"
            ),
        };
        match source {
            Some(Source::Variable) => {
                let variable = self.app().token_variable;
                format!("{make}, then put it in the variable {variable}")
            }
            _ => format!("{make}, then run: {}", self.command("login")),
        }
    }

    /// The address of the page where a person makes a token.
    pub(crate) fn token_page(&self) -> String {
        format!("{}{}", self.server(), self.app().token_page)
    }

    /// The way without a keychain, on an error of the keychain.
    pub(crate) fn keychain_hint(&self, error: CliError) -> CliError {
        error.or_hint(|| {
            format!(
                "On a machine with no keychain, set the variable {}",
                self.app().token_variable
            )
        })
    }
}
