//! Everything that a program gets from the computer, in one place, so that a
//! test can give it a computer of its own.

use std::cell::{Cell, RefCell};
use std::io::{self, BufRead, IsTerminal, Write};
use std::time::Duration;

use crate::error::CliError;
use crate::keychain::Keychain;

/// Keeps one token for each server. [`Machine::real`] uses the keychain of
/// the operating system.
///
/// The error of each function says why in its message, and never holds a
/// token.
pub(crate) trait TokenStore {
    /// The token for `server`, if there is one.
    ///
    /// # Errors
    /// When the store cannot be read.
    fn load(&self, server: &str) -> Result<Option<String>, CliError>;

    /// Keeps `token` for `server` and replaces an older one.
    ///
    /// # Errors
    /// When the store cannot be written.
    fn store(&self, server: &str, token: &str) -> Result<(), CliError>;

    /// Removes the token for `server`. `false`: there was none.
    ///
    /// # Errors
    /// When the store cannot be written.
    fn remove(&self, server: &str) -> Result<bool, CliError>;
}

/// The limits of one call to the server.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// The time to open the connection.
    pub connect: Duration,
    /// The time for the whole call.
    pub total: Duration,
    /// The size of an answer.
    pub bytes: usize,
}

impl Limits {
    pub(crate) const DEFAULT: Self = Self {
        connect: Duration::from_secs(10),
        total: Duration::from_secs(90),
        bytes: 32 * 1024 * 1024,
    };
}

/// One output: where it goes, and what is at the other end.
pub(crate) struct Stream {
    writer: RefCell<Box<dyn Write>>,
    /// The output goes to a terminal.
    pub terminal: bool,
    /// The width of the terminal in columns.
    pub width: Option<usize>,
    /// A write failed, and not because the reader went away.
    failed: Cell<bool>,
}

impl Stream {
    pub(crate) fn new(writer: Box<dyn Write>, width: Option<usize>, terminal: bool) -> Self {
        Self {
            writer: RefCell::new(writer),
            terminal,
            width: width.filter(|_| terminal),
            failed: Cell::new(false),
        }
    }

    /// Writes `text` at once. A closed pipe (`| head`) is not an error.
    pub(crate) fn write(&self, text: &str) -> io::Result<()> {
        let mut writer = self.writer.borrow_mut();
        let result = writer
            .write_all(text.as_bytes())
            .and_then(|()| writer.flush());
        match result {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
            Err(e) => {
                self.failed.set(true);
                Err(e)
            }
            Ok(()) => Ok(()),
        }
    }

    /// True after a write that failed.
    pub(crate) fn failed(&self) -> bool {
        self.failed.get()
    }
}

type Variables = Box<dyn Fn(&str) -> Option<String>>;
type Hidden = Box<dyn Fn(&str) -> io::Result<String>>;

/// The computer as the program sees it: the variables, the standard input,
/// both outputs, the keychain and the hidden question. Nothing else in this
/// crate reads the computer.
///
/// [`Machine::real`] is the computer of the person. The fake one for tests is
/// `testkit::Fake`.
pub struct Machine {
    pub(crate) variables: Variables,
    pub(crate) stdin: RefCell<Box<dyn BufRead>>,
    pub(crate) stdin_terminal: bool,
    pub(crate) stdout: Stream,
    pub(crate) stderr: Stream,
    pub(crate) tokens: Box<dyn TokenStore>,
    pub(crate) hidden: Hidden,
    pub(crate) limits: Limits,
}

impl Machine {
    /// This computer. `service` is the name of the program in the keychain
    /// ([`App::name`](crate::App::name)).
    #[must_use]
    pub fn real(service: &'static str) -> Self {
        let columns = |size: Option<(terminal_size::Width, _)>| size.map(|(w, _)| w.0.into());
        let (stdout, stderr) = (io::stdout(), io::stderr());
        let (out_width, err_width) = (
            columns(terminal_size::terminal_size_of(&stdout)),
            columns(terminal_size::terminal_size_of(&stderr)),
        );
        let (out_terminal, err_terminal) = (stdout.is_terminal(), stderr.is_terminal());
        Self {
            variables: Box::new(|name| std::env::var(name).ok()),
            stdin: RefCell::new(Box::new(io::BufReader::new(io::stdin()))),
            stdin_terminal: io::stdin().is_terminal(),
            stdout: Stream::new(Box::new(stdout), out_width, out_terminal),
            stderr: Stream::new(Box::new(stderr), err_width, err_terminal),
            tokens: Box::new(Keychain::new(service)),
            hidden: Box::new(|question| rpassword::prompt_password(question)),
            limits: Limits::DEFAULT,
        }
    }

    /// The variable `name`, when it is set and not empty.
    pub(crate) fn variable(&self, name: &str) -> Option<String> {
        let value = (self.variables)(name)?.trim().to_owned();
        (!value.is_empty()).then_some(value)
    }

    /// One line of the standard input, without the spaces around it.
    pub(crate) fn read_line(&self) -> Result<String, CliError> {
        let mut line = String::new();
        self.stdin
            .borrow_mut()
            .read_line(&mut line)
            .map_err(|e| CliError::local("input_error", format!("Cannot read the input: {e}")))?;
        Ok(line.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The README promises these numbers.
    #[test]
    fn the_limits_of_a_call() {
        let limits = Limits::DEFAULT;
        assert_eq!(limits.connect.as_secs(), 10);
        assert_eq!(limits.total.as_secs(), 90);
        assert_eq!(limits.bytes, 32 * 1024 * 1024);
    }
}
