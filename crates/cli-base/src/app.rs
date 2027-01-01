//! The plain data of a program.

/// What a program is: its name, its server and its token. Plain data, the
/// same for the whole life of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    /// The name that the person types, for example `files`. It is also the
    /// name of the service in the keychain.
    pub name: &'static str,
    /// The version, for example `env!("CARGO_PKG_VERSION")`.
    pub version: &'static str,
    /// One line that says what the program does.
    pub about: &'static str,
    /// The default server, for example `https://files.example.com`.
    pub server: &'static str,
    /// The variable with the address of another server, for example
    /// `FILES_SERVER`.
    pub server_variable: &'static str,
    /// The variable with a token, for a machine with no keychain, for
    /// example `FILES_TOKEN`.
    pub token_variable: &'static str,
    /// The start of every token, for example `files_`. It must not be empty:
    /// the program finds a token in an error text by this prefix and hides it.
    pub token_prefix: &'static str,
    /// The path of the page where a person makes a token, for example
    /// `/settings/tokens`.
    pub token_page: &'static str,
    /// The path of a `GET` route that describes the token of the request, for
    /// example `/api/v1/token`. `login`, `status` and `doctor` check the
    /// token with it. Without it they cannot check the token.
    pub token_route: Option<&'static str>,
    /// The web page of the program, for the help.
    pub website: Option<&'static str>,
    /// Where to report a problem, for the help.
    pub issues: Option<&'static str>,
}
