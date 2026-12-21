//! The selection rule: which provider an application uses, from its settings.

use crate::{InvalidInput, MailConfig, MailpitConfig, Message, PreparedRequest};

/// Settings name of the ZeptoMail "Send Mail" token.
pub const ZEPTOMAIL_TOKEN_VAR: &str = "ZEPTOMAIL_SEND_MAIL_TOKEN";
/// Settings name of the sender mailbox.
pub const EMAIL_FROM_VAR: &str = "EMAIL_FROM";
/// Settings name of the Mailpit base URL; setting it enables Mailpit.
pub const MAILPIT_URL_VAR: &str = "MAILPIT_URL";

const TOKEN_PREFIX: &str = "Zoho-enczapikey ";

/// Where an application sends mail. `NotConfigured` is explicit: every
/// [`Self::prepare`] on it fails with [`InvalidInput::NotConfigured`], so no
/// mail is dropped in silence. `Debug` never shows a token or a mailbox.
#[derive(Clone, Debug)]
pub enum MailTransport {
    /// The ZeptoMail HTTP API.
    ZeptoMail(MailConfig),
    /// A local Mailpit over HTTP.
    Mailpit(MailpitConfig),
    /// No provider is configured.
    NotConfigured,
}

impl MailTransport {
    /// Applies the selection rule to settings read by `var` (for example
    /// `std::env::var(name).ok()` or a Worker's `env.var(name)`):
    ///
    /// 1. ZeptoMail when `ZEPTOMAIL_SEND_MAIL_TOKEN` is set. It wins over
    ///    Mailpit. `EMAIL_FROM` is then required. A leading
    ///    `Zoho-enczapikey ` on the token is removed.
    /// 2. Else Mailpit when `MAILPIT_URL` is set. `EMAIL_FROM` is required,
    ///    and a non-loopback URL is refused with [`InvalidInput::MailpitUrl`].
    /// 3. Else [`MailTransport::NotConfigured`].
    ///
    /// Empty or blank values count as unset. A setting that is present but
    /// invalid is an error, never a fall-through to the next provider.
    pub fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        application_namespace: &str,
    ) -> Result<Self, InvalidInput> {
        let set = |name: &str| {
            var(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let sender = set(EMAIL_FROM_VAR);
        if let Some(token) = set(ZEPTOMAIL_TOKEN_VAR) {
            let token = strip_prefix(&token);
            let sender = sender.ok_or(InvalidInput::Sender)?;
            return MailConfig::new(token, sender, application_namespace).map(Self::ZeptoMail);
        }
        if let Some(url) = set(MAILPIT_URL_VAR) {
            let sender = sender.ok_or(InvalidInput::Sender)?;
            return MailpitConfig::new(&url, sender, application_namespace).map(Self::Mailpit);
        }
        Ok(Self::NotConfigured)
    }

    /// Returns true unless this is [`MailTransport::NotConfigured`].
    pub fn is_configured(&self) -> bool {
        !matches!(self, Self::NotConfigured)
    }

    /// Validates and serializes one request for the selected provider.
    pub fn prepare(&self, message: &Message) -> Result<PreparedRequest, InvalidInput> {
        match self {
            Self::ZeptoMail(config) => config.prepare(message),
            Self::Mailpit(config) => config.prepare(message),
            Self::NotConfigured => Err(InvalidInput::NotConfigured),
        }
    }
}

impl From<MailConfig> for MailTransport {
    fn from(config: MailConfig) -> Self {
        Self::ZeptoMail(config)
    }
}

impl From<MailpitConfig> for MailTransport {
    fn from(config: MailpitConfig) -> Self {
        Self::Mailpit(config)
    }
}

/// The token without a leading `Zoho-enczapikey ` (any case).
fn strip_prefix(token: &str) -> &str {
    token
        .get(..TOKEN_PREFIX.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(TOKEN_PREFIX))
        .and_then(|_| token.get(TOKEN_PREFIX.len()..))
        .map_or(token, str::trim)
}
