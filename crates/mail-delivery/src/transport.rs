//! The selection rule: which provider an application uses, from its settings.

use crate::{InvalidInput, MailConfig, MailpitConfig, Message, PreparedRequest};

/// Settings name of the ZeptoMail "Send Mail" token.
pub const ZEPTOMAIL_TOKEN_VAR: &str = "ZEPTOMAIL_SEND_MAIL_TOKEN";
/// Settings name of the sender mailbox.
pub const EMAIL_FROM_VAR: &str = "EMAIL_FROM";
/// Settings name of the optional sender display name. When it is set, it
/// must pass [`crate::MailConfig::with_sender_name`].
pub const EMAIL_FROM_NAME_VAR: &str = "EMAIL_FROM_NAME";
/// Settings name of the Mailpit base URL.
pub const MAILPIT_URL_VAR: &str = "MAILPIT_URL";
/// Settings name of the Mailpit switch: exactly `true` enables Mailpit,
/// together with [`MAILPIT_URL_VAR`]; `false` or unset disables it.
pub const MAILPIT_ENABLED_VAR: &str = "MAILPIT_ENABLED";

/// Where the application runs, as the host's code declares it (not a
/// setting, so a missing variable cannot turn production into development).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deployment {
    /// Production: Mailpit is refused with [`InvalidInput::MailpitInProduction`].
    Production,
    /// Development or test: Mailpit may be enabled explicitly.
    Development,
}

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
    /// 1. In [`Deployment::Production`], `MAILPIT_ENABLED=true` is an error
    ///    ([`InvalidInput::MailpitInProduction`]), whatever else is set.
    /// 2. ZeptoMail when `ZEPTOMAIL_SEND_MAIL_TOKEN` is set. It wins over
    ///    Mailpit. `EMAIL_FROM` is then required. A leading
    ///    `Zoho-enczapikey ` on the token is removed. A token that is
    ///    present but empty or blank is [`InvalidInput::Credential`].
    /// 3. Else Mailpit when `MAILPIT_ENABLED` is exactly `true` and
    ///    `MAILPIT_URL` is set. `EMAIL_FROM` is required, and a non-loopback
    ///    URL is refused with [`InvalidInput::MailpitUrl`]. `MAILPIT_URL`
    ///    without the switch is [`InvalidInput::MailpitDisabled`], so a
    ///    deployment that lost its token fails loudly.
    /// 4. Else [`MailTransport::NotConfigured`].
    ///
    /// With a provider, `EMAIL_FROM_NAME` (optional) is the sender display
    /// name. An empty or blank value counts as absent; any other invalid
    /// value is [`InvalidInput::SenderName`].
    ///
    /// A setting that is present but invalid is an error, never a
    /// fall-through to the next provider.
    pub fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        application_namespace: &str,
        deployment: Deployment,
    ) -> Result<Self, InvalidInput> {
        let present = |name: &str| var(name).map(|value| value.trim().to_owned());
        let enabled = match present(MAILPIT_ENABLED_VAR).as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => return Err(InvalidInput::MailpitSwitch),
        };
        if enabled && deployment == Deployment::Production {
            return Err(InvalidInput::MailpitInProduction);
        }
        let sender = present(EMAIL_FROM_VAR).filter(|value| !value.is_empty());
        // Compose files pass an empty value for a listed variable that is
        // not set: an empty or blank name is no name.
        let name = present(EMAIL_FROM_NAME_VAR).filter(|value| !value.is_empty());
        if let Some(token) = present(ZEPTOMAIL_TOKEN_VAR) {
            let token = strip_prefix(&token);
            if token.is_empty() {
                return Err(InvalidInput::Credential);
            }
            let sender = sender.ok_or(InvalidInput::Sender)?;
            let config = MailConfig::new(token, sender, application_namespace)?;
            return match name {
                Some(name) => config.with_sender_name(name),
                None => Ok(config),
            }
            .map(Self::ZeptoMail);
        }
        match (present(MAILPIT_URL_VAR), enabled) {
            (Some(url), _) if url.is_empty() => Err(InvalidInput::MailpitUrl),
            (Some(url), true) => {
                let sender = sender.ok_or(InvalidInput::Sender)?;
                let config = MailpitConfig::new(&url, sender, application_namespace)?;
                match name {
                    Some(name) => config.with_sender_name(name),
                    None => Ok(config),
                }
                .map(Self::Mailpit)
            }
            (Some(_), false) => Err(InvalidInput::MailpitDisabled),
            (None, true) => Err(InvalidInput::MailpitUrl),
            (None, false) => Ok(Self::NotConfigured),
        }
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
