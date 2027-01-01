//! Which server the program calls: the flag, the variable or the default.

use reqwest::Url;

use crate::app::App;
use crate::error::CliError;

/// Where the address of the server came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    Flag,
    Variable,
    Default,
}

impl Origin {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Variable => "variable",
            Self::Default => "default",
        }
    }
}

/// The server of this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Server {
    /// `https://host[:port]`, with no slash at the end.
    pub address: String,
    /// Where the address came from.
    pub origin: Origin,
    /// The token of the variable may go to this server: it is the default
    /// server or the server of the variable. An address that came only from
    /// the flag never gets it, because an agent can be told to add a flag.
    pub trusted: bool,
}

impl Server {
    /// The server from the flag, else from the variable, else the default.
    ///
    /// # Errors
    /// `usage_error` for an address that is not a safe origin.
    pub(crate) fn choose(
        app: &App,
        flag: Option<&str>,
        variable: Option<&str>,
    ) -> Result<Self, CliError> {
        let variable = variable.map(str::trim).filter(|v| !v.is_empty());
        let (raw, name, origin) = match (flag, variable) {
            (Some(raw), _) => (raw, "--server", Origin::Flag),
            (None, Some(raw)) => (raw, app.server_variable, Origin::Variable),
            (None, None) => (app.server, "the default server", Origin::Default),
        };
        let address = address(raw).map_err(|reason| {
            // Before an `@` there can be a password.
            let shown = if raw.contains('@') {
                String::new()
            } else {
                format!(" {raw:?}")
            };
            CliError::usage(format!("{name}{shown} {reason}"))
                .hint(format!("Use an address such as {}", app.server))
        })?;
        let known = [Some(app.server), variable];
        let trusted = known
            .into_iter()
            .flatten()
            .any(|raw| self::address(raw).is_ok_and(|known| known == address));
        Ok(Self {
            address,
            origin,
            trusted,
        })
    }
}

/// `raw` as an origin. Plain `http` is only for the own computer, so a token
/// never crosses a network without encryption.
fn address(raw: &str) -> Result<String, &'static str> {
    let url = Url::parse(raw.trim()).map_err(|_| "is not a full address")?;
    let host = url.host_str().unwrap_or_default();
    match url.scheme() {
        "https" => {}
        "http" if matches!(host, "localhost" | "127.0.0.1" | "[::1]") => {}
        "http" => return Err("has no encryption: plain http is only for localhost"),
        _ => return Err("must start with https://"),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("must not contain a name or a password");
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err("must have no path");
    }
    // The address is a part of the commands in the hints, so it must be one
    // plain word in every shell.
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-._:[]".contains(c))
    {
        return Err("has a character that is not allowed in a host name");
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_addresses_become_an_origin() {
        for (raw, want) in [
            ("https://files.example/", "https://files.example"),
            (" HTTPS://Files.Example:443 ", "https://files.example"),
            ("https://files.example:8443", "https://files.example:8443"),
            ("http://localhost:8787", "http://localhost:8787"),
            ("http://127.0.0.1:8787/", "http://127.0.0.1:8787"),
            ("http://[::1]:8787", "http://[::1]:8787"),
        ] {
            assert_eq!(address(raw).as_deref(), Ok(want), "{raw}");
        }
    }

    #[test]
    fn other_addresses_are_refused() {
        for raw in [
            "http://files.example",
            "http://localhost.files.example",
            "http://127.0.0.1.files.example",
            "http://192.168.1.2",
            "http://0.0.0.0",
            "ftp://files.example",
            "files.example",
            "https://files.example/app",
            "https://files.example/?x=1",
            "https://files.example@other.example",
            "https://a;b.example",
            "",
        ] {
            assert!(address(raw).is_err(), "{raw}");
        }
    }
}
