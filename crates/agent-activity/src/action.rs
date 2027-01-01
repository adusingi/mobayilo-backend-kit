//! The record of one call, as the host gives it.

/// What a call does for other people. The product says it for each tool: a
/// registry knows if a tool writes, but not who can see the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// It changes nothing.
    Read,
    /// It changes something that only the principal can see.
    Change,
    /// Other people can see the result: a page goes live, a message is sent.
    Publish,
}

impl Effect {
    /// The stored text: `read`, `change` or `publish`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Change => "change",
            Self::Publish => "publish",
        }
    }
}

/// One call of a tool by an active token. It deliberately has no `Debug`:
/// the principal can be an email address.
#[derive(Clone, Copy)]
pub struct Action<'a> {
    /// The app, the same text as for its tokens.
    pub app: &'a str,
    /// Whose agent it is: the principal of the token, 1 to 255 bytes of
    /// visible ASCII.
    pub principal: &'a str,
    /// When, in Unix seconds.
    pub at: i64,
    /// The row id of the token.
    pub token_id: i64,
    /// The name of the token now. The record keeps it when the token goes.
    pub token_name: &'a str,
    /// The name of the tool, from the registry and never from the caller.
    pub tool: &'a str,
    /// The interface of the call, for example `mcp`.
    pub interface: &'a str,
    /// `ok`, or the stable code of the error, for example `forbidden`.
    pub outcome: &'a str,
    /// What the tool does.
    pub effect: Effect,
    /// What the call was about, if the product can say it: an id or a link
    /// that the product made, never a text of the caller. Empty is `None`.
    pub target: Option<&'a str>,
}
