//! The fail-closed policy for sign-in emails: per address and client, per
//! client, and per address and principal, per hour and per day.

use crate::{Delivery, Error, IssuedChallenge};

/// One day in seconds: the long window, and the age at which housekeeping
/// deletes rows.
pub(crate) const DAY: i64 = 24 * 60 * 60;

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
/// - **Code mails** (`code_mails_per_day`): emails with a code in a day, per
///   address **and** per principal (a principal with several addresses
///   shares one budget). Past it, the email carries only the link.
/// - **Mails per address** (`mails_per_address_per_day`): every email to
///   one address in a day; past it, refuse. This bounds mail bombing.
///
/// The SQL statement [`crate::sql::RECORD_SEND`] applies every limit and
/// records the send in one guarded `INSERT`, as step 1 of the issue batch,
/// so parallel requests cannot pass a limit together.
/// [`SendLimits::decide`] turns its result into a decision and refuses on
/// every error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendLimits {
    address_client_per_hour: u32,
    address_client_per_day: u32,
    client_per_hour: u32,
    client_per_day: u32,
    code_mails_per_day: u32,
    mails_per_address_per_day: u32,
}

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
    /// An address or client limit is reached.
    LimitReached,
    /// The limiter failed or gave an unexpected result. The request is
    /// refused: the limiter fails closed.
    LimiterUnavailable,
}

impl SendLimits {
    /// Builds the limits. Every limit must be at least one, an hourly limit
    /// must not be above the daily limit of the same subject, and the code
    /// cap must not be above the mail cap.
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
            })
            .ok_or(Error::InvalidPolicy)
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

    /// Decides from the result of [`crate::sql::RECORD_SEND`], step 1 of
    /// [`crate::sql::issue`]: the `with_code` column of the rows that it
    /// returned, or the storage error. Only a `Send` releases the secrets of
    /// `issued`; a refusal drops them.
    ///
    /// `[1]`: send the code and the link. `[0]`: send the link only (the
    /// code is dropped here, and the stored challenge accepts no code).
    /// `[]`: a limit is reached. An error, or anything else, refuses.
    pub fn decide<E>(self, issued: IssuedChallenge, with_code: Result<&[i64], E>) -> SendDecision {
        match with_code {
            Ok([]) => SendDecision::Refuse(SendRefusal::LimitReached),
            Ok([flag @ (0 | 1)]) => SendDecision::Send(Box::new(Delivery::new(issued, *flag == 1))),
            Ok(_) | Err(_) => SendDecision::Refuse(SendRefusal::LimiterUnavailable),
        }
    }
}

impl Default for SendLimits {
    /// 3 emails per address and client per hour and 10 per day; 10 per
    /// client per hour and 50 per day; 10 emails with a code per address
    /// and per principal per day; 50 emails per address per day.
    fn default() -> Self {
        Self {
            address_client_per_hour: 3,
            address_client_per_day: 10,
            client_per_hour: 10,
            client_per_day: 50,
            code_mails_per_day: 10,
            mails_per_address_per_day: 50,
        }
    }
}
