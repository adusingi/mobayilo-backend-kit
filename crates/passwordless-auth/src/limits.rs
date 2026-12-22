//! The fail-closed policy for sign-in emails: per address and client, per
//! client, per network, and per address and principal, per hour and per
//! day, and the ration of emails that carry a code (review 10, finding M1).

use crate::{Delivery, Error, IssuedChallenge};

/// One day in seconds: the long window, and the age at which housekeeping
/// deletes rows.
pub(crate) const DAY: i64 = 24 * 60 * 60;

/// Whether sign-in emails may carry a six-digit code.
///
/// A code can be guessed (one in a million per attempt); a link cannot. So
/// codes are rationed, and a host can turn them off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodePolicy {
    /// An email carries a code while the code rations of [`SendLimits`]
    /// allow it, and only the link past them.
    #[default]
    Rationed,
    /// No email carries a code: every challenge accepts the link only, so
    /// no guessable secret exists at all.
    LinkOnly,
}

/// How many sign-in emails may be sent, to whom, and which carry a code.
///
/// The rule (review 08, finding A2): asking for an address never locks its
/// owner out cheaply. Past the code cap the email carries only the link (no
/// code, so nothing to guess); only past the higher mail cap is it refused.
///
/// - **Address and client together** (`address_client_per_hour`,
///   `address_client_per_day`): each client has its own budget for each
///   address.
/// - **Client** (`client_per_hour`, `client_per_day`): all addresses that one
///   client asks for.
/// - **Network** (`network_per_day`): all emails that the clients of one
///   network cause in a day (for example an IPv6 /48 with its 65 536 /64
///   clients). It bounds the mail bill of one network. Default
///   [`DEFAULT_NETWORK_MAILS_PER_DAY`]; [`SendLimits::with_network_per_day`]
///   changes it.
/// - **Code mails** (`code_mails_per_day`): emails with a code in a day, per
///   address **and** per principal (a principal with several addresses
///   shares one ration). Past it, the email carries only the link.
/// - **Code mails of the app** (`app_code_mails_per_hour`): emails with a
///   code in one hour for the whole application, whatever the number of
///   clients. Past it, every email carries only the link until the hour
///   slides on. This bounds a mass attack on many accounts.
/// - **Mails per address** (`mails_per_address_per_day`): every email to
///   one address in a day; past it, refuse. This bounds mail bombing.
/// - **Code policy** ([`CodePolicy`]): `LinkOnly` turns codes off.
///
/// Only the mail limits refuse. A code limit that is reached, or a limiter
/// result that is not a clear "with code", gives a link-only email, never
/// an email with a code. A storage error refuses, because then no
/// challenge was stored.
///
/// The SQL statement [`crate::sql::RECORD_SEND`] applies every limit and
/// records the send in one guarded `INSERT`, as step 1 of the issue batch,
/// so parallel requests cannot pass a limit together, and the app-wide
/// count is part of the same statement. [`IssuedChallenge::decide`] turns
/// its result into a decision. Give the limits once, in the
/// [`crate::sql::SendSubject`] of the issue batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendLimits {
    address_client_per_hour: u32,
    address_client_per_day: u32,
    client_per_hour: u32,
    client_per_day: u32,
    code_mails_per_day: u32,
    mails_per_address_per_day: u32,
    app_code_mails_per_hour: u32,
    network_per_day: u32,
    codes: CodePolicy,
}

/// The default app-wide ration: emails with a code per hour for the whole
/// application. A host changes it with
/// [`SendLimits::with_app_code_mails_per_hour`].
pub const DEFAULT_APP_CODE_MAILS_PER_HOUR: u32 = 1_000;

/// The default limit of one network: emails per day that all clients of
/// one network cause together. A host changes it with
/// [`SendLimits::with_network_per_day`].
pub const DEFAULT_NETWORK_MAILS_PER_DAY: u32 = 200;

/// Whether the host may send the sign-in email. Deliberately without
/// `Debug` and `Clone`: [`Self::Send`] holds the secrets.
pub enum SendDecision {
    /// The send is recorded and the issue batch stored the challenge; send
    /// the email and set the pending cookie, from the [`Delivery`].
    Send(Box<Delivery>),
    /// The issue batch stored no challenge; send no email.
    Refuse(SendRefusal),
}

/// Why a sign-in email is refused. Show the user the same neutral message for
/// both, so that the reply does not reveal whether an address is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendRefusal {
    /// An address, client or network limit is reached.
    LimitReached,
    /// The limiter failed or gave an unexpected result. The request is
    /// refused: the limiter fails closed.
    LimiterUnavailable,
}

impl SendLimits {
    /// Builds the limits, with the default app-wide code ration
    /// ([`DEFAULT_APP_CODE_MAILS_PER_HOUR`]), the default network limit
    /// ([`DEFAULT_NETWORK_MAILS_PER_DAY`]) and [`CodePolicy::Rationed`].
    /// Every limit must be at least one, an hourly limit must not be above
    /// the daily limit of the same subject, and the code cap must not be
    /// above the mail cap.
    pub fn new(
        address_client_per_hour: u32,
        address_client_per_day: u32,
        client_per_hour: u32,
        client_per_day: u32,
        code_mails_per_day: u32,
        mails_per_address_per_day: u32,
    ) -> Result<Self, Error> {
        let valid = address_client_per_hour >= 1
            && client_per_hour >= 1
            && code_mails_per_day >= 1
            && address_client_per_hour <= address_client_per_day
            && client_per_hour <= client_per_day
            && code_mails_per_day <= mails_per_address_per_day;
        valid
            .then_some(Self {
                address_client_per_hour,
                address_client_per_day,
                client_per_hour,
                client_per_day,
                code_mails_per_day,
                mails_per_address_per_day,
                app_code_mails_per_hour: DEFAULT_APP_CODE_MAILS_PER_HOUR,
                network_per_day: DEFAULT_NETWORK_MAILS_PER_DAY,
                codes: CodePolicy::Rationed,
            })
            .ok_or(Error::InvalidPolicy)
    }

    /// Sets the app-wide ration: emails with a code per hour for the whole
    /// application (a host setting). It must be at least one; to turn codes
    /// off, use [`CodePolicy::LinkOnly`].
    pub fn with_app_code_mails_per_hour(self, limit: u32) -> Result<Self, Error> {
        (limit >= 1)
            .then_some(Self {
                app_code_mails_per_hour: limit,
                ..self
            })
            .ok_or(Error::InvalidPolicy)
    }

    /// Sets the network limit: emails per day that all clients of one
    /// network cause together (a host setting). It must be at least one.
    /// A limit below `client_per_day` is allowed: then the network limit
    /// binds first.
    pub fn with_network_per_day(self, limit: u32) -> Result<Self, Error> {
        (limit >= 1)
            .then_some(Self {
                network_per_day: limit,
                ..self
            })
            .ok_or(Error::InvalidPolicy)
    }

    /// Sets the code policy.
    pub fn with_code_policy(self, codes: CodePolicy) -> Self {
        Self { codes, ..self }
    }

    /// Emails to one address caused by one client in one hour.
    pub fn address_client_per_hour(self) -> u32 {
        self.address_client_per_hour
    }

    /// Emails to one address caused by one client in one day.
    pub fn address_client_per_day(self) -> u32 {
        self.address_client_per_day
    }

    /// Emails per client (for example an IP address or prefix) in one hour.
    pub fn client_per_hour(self) -> u32 {
        self.client_per_hour
    }

    /// Emails per client in one day.
    pub fn client_per_day(self) -> u32 {
        self.client_per_day
    }

    /// Emails with a code in one day, per address and per principal.
    pub fn code_mails_per_day(self) -> u32 {
        self.code_mails_per_day
    }

    /// Emails of any kind to one address in one day.
    pub fn mails_per_address_per_day(self) -> u32 {
        self.mails_per_address_per_day
    }

    /// Emails with a code in one hour for the whole application.
    pub fn app_code_mails_per_hour(self) -> u32 {
        self.app_code_mails_per_hour
    }

    /// Emails per network (all its clients together) in one day.
    pub fn network_per_day(self) -> u32 {
        self.network_per_day
    }

    /// Whether emails may carry a code.
    pub fn code_policy(self) -> CodePolicy {
        self.codes
    }
}

impl IssuedChallenge {
    /// Decides from the result of [`crate::sql::RECORD_SEND`], step 1 of
    /// [`crate::sql::issue`]: the `with_code` column of the rows that it
    /// returned, or the storage error. Only a `Send` releases the secrets;
    /// a refusal drops them.
    ///
    /// `[1]`: send the code and the link. Any other single value (`[0]`, or
    /// an unexpected one): send the link only; the code is dropped here,
    /// and the stored challenge accepts no code. `[]`: a mail limit is
    /// reached. An error, or more than one row, refuses.
    ///
    /// The decision takes no [`SendLimits`] (review 12, L2): the limits of
    /// the [`crate::sql::SendSubject`] that built the issue batch are the
    /// only source of the code policy, so the email carries a code exactly
    /// when the stored challenge compares code guesses. A second value that
    /// disagrees cannot be passed:
    ///
    /// ```compile_fail,E0599
    /// # use passwordless_auth::{CodePolicy, IssuedChallenge, SendLimits};
    /// # fn host(new: IssuedChallenge, rows: &[i64]) {
    /// let link_only = SendLimits::default().with_code_policy(CodePolicy::LinkOnly);
    /// let _ = link_only.decide::<()>(new, Ok(rows));
    /// # }
    /// ```
    ///
    /// This function trusts the slice (review 10, N1). A host that calls
    /// it without running the issue batch, or with a forged slice, gets
    /// secrets that cannot sign in (no challenge row exists, or it accepts
    /// no code), but it bypasses the mail limits. Always pass the rows of
    /// step 1 of [`crate::sql::issue`].
    pub fn decide<E>(self, with_code: Result<&[i64], E>) -> SendDecision {
        match with_code {
            Ok([]) => SendDecision::Refuse(SendRefusal::LimitReached),
            Ok([flag]) => SendDecision::Send(Box::new(Delivery::new(self, *flag == 1))),
            Ok(_) | Err(_) => SendDecision::Refuse(SendRefusal::LimiterUnavailable),
        }
    }
}

impl Default for SendLimits {
    /// 3 emails per address and client per hour and 10 per day; 10 per
    /// client per hour and 50 per day; 3 emails with a code per address
    /// and per principal per day; 1 000 emails with a code per hour for the
    /// application; 50 emails per address per day; 200 emails per network
    /// per day; codes rationed.
    fn default() -> Self {
        Self {
            address_client_per_hour: 3,
            address_client_per_day: 10,
            client_per_hour: 10,
            client_per_day: 50,
            code_mails_per_day: 3,
            mails_per_address_per_day: 50,
            app_code_mails_per_hour: DEFAULT_APP_CODE_MAILS_PER_HOUR,
            network_per_day: DEFAULT_NETWORK_MAILS_PER_DAY,
            codes: CodePolicy::Rationed,
        }
    }
}
