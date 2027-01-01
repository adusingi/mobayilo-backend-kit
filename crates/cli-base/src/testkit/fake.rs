//! A computer that is not real: it has only what the test gives it, and it
//! keeps what the program prints.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Cursor, Write};
use std::rc::Rc;
use std::time::Duration;

use crate::error::CliError;
use crate::machine::{Limits, Machine, Stream, TokenStore};
use crate::program::Program;

/// The result of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The exit code.
    pub exit: u8,
    /// Everything on standard output.
    pub stdout: String,
    /// Everything on standard error.
    pub stderr: String,
}

/// A computer for tests. It starts with no variables, no terminal and an
/// empty keychain. Its keychain stays between two runs, so a test can run
/// `login` and then another command.
#[derive(Clone)]
pub struct Fake {
    variables: BTreeMap<String, String>,
    stdin: String,
    stdin_terminal: bool,
    stdout_width: Option<usize>,
    stderr_width: Option<usize>,
    hidden: Option<String>,
    write_error: Option<io::ErrorKind>,
    message_error: Option<io::ErrorKind>,
    limits: Limits,
    tokens: Tokens,
}

impl Default for Fake {
    fn default() -> Self {
        Self::new()
    }
}

impl Fake {
    /// A computer with nothing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            variables: BTreeMap::new(),
            stdin: String::new(),
            stdin_terminal: false,
            stdout_width: None,
            stderr_width: None,
            hidden: None,
            write_error: None,
            message_error: None,
            limits: Limits::DEFAULT,
            tokens: Tokens::default(),
        }
    }

    /// Sets a variable.
    #[must_use]
    pub fn variable(mut self, name: &str, value: &str) -> Self {
        self.variables.insert(name.to_owned(), value.to_owned());
        self
    }

    /// The text of the standard input.
    #[must_use]
    pub fn stdin(mut self, text: &str) -> Self {
        self.stdin = text.to_owned();
        self
    }

    /// The input and both outputs are a terminal with this many columns.
    #[must_use]
    pub const fn terminal(self, width: usize) -> Self {
        self.stdin_terminal(true)
            .stdout_terminal(Some(width))
            .stderr_terminal(Some(width))
    }

    /// Only the standard input: it is a terminal, or not (`other | program`).
    #[must_use]
    pub const fn stdin_terminal(mut self, terminal: bool) -> Self {
        self.stdin_terminal = terminal;
        self
    }

    /// Only the standard output: a terminal with this many columns, or none
    /// (`program | other`).
    #[must_use]
    pub const fn stdout_terminal(mut self, width: Option<usize>) -> Self {
        self.stdout_width = width;
        self
    }

    /// Only the standard error: a terminal with this many columns, or none.
    #[must_use]
    pub const fn stderr_terminal(mut self, width: Option<usize>) -> Self {
        self.stderr_width = width;
        self
    }

    /// The answer to the hidden question. Without it the question fails.
    #[must_use]
    pub fn hidden_answer(mut self, text: &str) -> Self {
        self.hidden = Some(text.to_owned());
        self
    }

    /// Every write to standard output fails with this error.
    #[must_use]
    pub const fn write_error(mut self, kind: io::ErrorKind) -> Self {
        self.write_error = Some(kind);
        self
    }

    /// Every write to standard error fails with this error.
    #[must_use]
    pub const fn message_error(mut self, kind: io::ErrorKind) -> Self {
        self.message_error = Some(kind);
        self
    }

    /// Other limits for a call: the whole time and the size of an answer.
    #[must_use]
    pub const fn limits(mut self, time: Duration, bytes: usize) -> Self {
        self.limits = Limits {
            connect: time,
            total: time,
            bytes,
        };
        self
    }

    /// Puts a token for `server` in the keychain.
    #[must_use]
    pub fn token(self, server: &str, token: &str) -> Self {
        let mut saved = self.tokens.saved.borrow_mut();
        saved.insert(server.to_owned(), token.to_owned());
        drop(saved);
        self
    }

    /// The keychain cannot be used, as on a server with no desktop.
    #[must_use]
    pub const fn no_keychain(mut self) -> Self {
        self.tokens.broken = true;
        self
    }

    /// The token for `server` in the keychain.
    #[must_use]
    pub fn saved_token(&self, server: &str) -> Option<String> {
        self.tokens.saved.borrow().get(server).cloned()
    }

    /// Runs `program` on this computer. The first of `args` is its name.
    pub fn run<T: Into<OsString>>(
        &self,
        program: &Program,
        args: impl IntoIterator<Item = T>,
    ) -> Run {
        let (stdout, stderr) = (Page::new(self.write_error), Page::new(self.message_error));
        let stream = |page: &Page, width: Option<usize>| {
            Stream::new(Box::new(page.clone()), width, width.is_some())
        };
        let variables = self.variables.clone();
        let hidden = self.hidden.clone();
        let machine = Machine {
            variables: Box::new(move |name| variables.get(name).cloned()),
            stdin: RefCell::new(Box::new(Cursor::new(self.stdin.clone().into_bytes()))),
            stdin_terminal: self.stdin_terminal,
            stdout: stream(&stdout, self.stdout_width),
            stderr: stream(&stderr, self.stderr_width),
            tokens: Box::new(self.tokens.clone()),
            hidden: Box::new(move |_| {
                hidden
                    .clone()
                    .ok_or_else(|| io::Error::other("no answer in this test"))
            }),
            limits: self.limits,
        };
        let exit = program.run(args, machine);
        Run {
            exit,
            stdout: stdout.text(),
            stderr: stderr.text(),
        }
    }
}

/// An output that keeps its text.
#[derive(Clone)]
struct Page {
    bytes: Rc<RefCell<Vec<u8>>>,
    error: Option<io::ErrorKind>,
}

impl Page {
    fn new(error: Option<io::ErrorKind>) -> Self {
        Self {
            bytes: Rc::default(),
            error,
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes.borrow()).into_owned()
    }
}

impl Write for Page {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(kind) = self.error {
            return Err(kind.into());
        }
        self.bytes.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A keychain in memory.
#[derive(Clone, Default)]
struct Tokens {
    saved: Rc<RefCell<BTreeMap<String, String>>>,
    broken: bool,
}

impl Tokens {
    fn usable(&self) -> Result<(), CliError> {
        if self.broken {
            return Err(CliError::local(
                "keychain_error",
                "The keychain cannot be used: there is none",
            ));
        }
        Ok(())
    }
}

impl TokenStore for Tokens {
    fn load(&self, server: &str) -> Result<Option<String>, CliError> {
        self.usable()?;
        Ok(self.saved.borrow().get(server).cloned())
    }

    fn store(&self, server: &str, token: &str) -> Result<(), CliError> {
        self.usable()?;
        let mut saved = self.saved.borrow_mut();
        saved.insert(server.to_owned(), token.to_owned());
        Ok(())
    }

    fn remove(&self, server: &str) -> Result<bool, CliError> {
        self.usable()?;
        Ok(self.saved.borrow_mut().remove(server).is_some())
    }
}
