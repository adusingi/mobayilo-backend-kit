//! The keychain of the operating system: macOS Keychain, Windows Credential
//! Manager, and the Secret Service on Linux.

use keyring::{Entry, Error};

use crate::error::CliError;
use crate::machine::TokenStore;

/// One entry for each server: the service is the name of the program, the
/// account is the address of the server.
pub(crate) struct Keychain {
    service: &'static str,
}

impl Keychain {
    pub(crate) const fn new(service: &'static str) -> Self {
        Self { service }
    }

    fn entry(&self, server: &str) -> Result<Entry, CliError> {
        Entry::new(self.service, server).map_err(|e| failed(&e))
    }
}

impl TokenStore for Keychain {
    fn load(&self, server: &str) -> Result<Option<String>, CliError> {
        match self.entry(server)?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(failed(&e)),
        }
    }

    fn store(&self, server: &str, token: &str) -> Result<(), CliError> {
        self.entry(server)?
            .set_password(token)
            .map_err(|e| failed(&e))
    }

    fn remove(&self, server: &str) -> Result<bool, CliError> {
        match self.entry(server)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(Error::NoEntry) => Ok(false),
            Err(e) => Err(failed(&e)),
        }
    }
}

/// `keychain_error`. The text of these errors names the cause and never the
/// password (`BadEncoding` prints no bytes).
fn failed(error: &Error) -> CliError {
    CliError::local(
        "keychain_error",
        format!("The keychain cannot be used: {error}"),
    )
}
