//! The fail-closed policy for sign-in emails: per address and per client,
//! per hour and per day.

use crate::Error;

/// One day in seconds: the long window, and the age at which housekeeping
/// deletes rows.
pub(crate) const DAY: i64 = 24 * 60 * 60;

/// How many sign-in emails may be sent, and to whom.
///
/// The rule (review 04, finding L2): one client cannot lock an address out.
///
/// - **Address and client together** (`address_client_per_hour`,
///   `address_client_per_day`): each client has its own budget for each
///   address, so one client that uses all of it leaves the budget of the
///   owner's client untouched.
/// - **Client** (`client_per_hour`, `client_per_day`): all addresses that one
///   client asks for.
/// - **Address** (`clients_per_address_per_day`): how many different clients
///   may cause emails to one address in a day. A client that already caused
///   one in the day is not new and is not refused by this limit. This bounds
///   the mail one address receives from many clients.
///
/// The remaining risk: an attacker with `clients_per_address_per_day`
/// clients can block a new client of the owner for a day; the owner's
/// client that asked earlier the same day keeps its budget.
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
    clients_per_address_per_day: u32,
}

/// Whether the host may send the sign-in email.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendDecision {
    /// The send is recorded and the issue batch stored the challenge; send
    /// the email and set the pending cookie.
    Send,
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
    /// Builds the limits. Every limit must be at least one, and an hourly
    /// limit must not be above the daily limit of the same subject.
    pub fn new(
        address_client_per_hour: u32,
        address_client_per_day: u32,
        client_per_hour: u32,
        client_per_day: u32,
        clients_per_address_per_day: u32,
    ) -> Result<Self, Error> {
        let valid = address_client_per_hour >= 1
            && client_per_hour >= 1
            && clients_per_address_per_day >= 1
            && address_client_per_hour <= address_client_per_day
            && client_per_hour <= client_per_day;
        valid
            .then_some(Self {
                address_client_per_hour,
                address_client_per_day,
                client_per_hour,
                client_per_day,
                clients_per_address_per_day,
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

    /// Different clients that may cause emails to one address in one day.
    pub fn clients_per_address_per_day(self) -> u32 {
        self.clients_per_address_per_day
    }

    /// Decides from the result of [`crate::sql::RECORD_SEND`], step 1 of
    /// [`crate::sql::issue`]: the number of rows that the guarded `INSERT`
    /// wrote, or the storage error.
    ///
    /// One row means the send is recorded. Zero rows means a limit is
    /// reached. An error, or any other count, refuses the request.
    pub fn decide<E>(self, rows_written: Result<u64, E>) -> SendDecision {
        match rows_written {
            Ok(1) => SendDecision::Send,
            Ok(0) => SendDecision::Refuse(SendRefusal::LimitReached),
            Ok(_) | Err(_) => SendDecision::Refuse(SendRefusal::LimiterUnavailable),
        }
    }
}

impl Default for SendLimits {
    /// 3 emails per address and client per hour and 10 per day; 10 per
    /// client per hour and 50 per day; 3 different clients per address per
    /// day (so at most 30 emails to one address in a day).
    fn default() -> Self {
        Self {
            address_client_per_hour: 3,
            address_client_per_day: 10,
            client_per_hour: 10,
            client_per_day: 50,
            clients_per_address_per_day: 3,
        }
    }
}
