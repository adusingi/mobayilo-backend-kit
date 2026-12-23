//! The checked input of one subscribe (the list, the address, a name and
//! the source) and of one confirm (the name and the consent version that
//! the person who has the inbox chose).

use crate::Error;

/// The longest address, in bytes (the limit of `mail-delivery`).
pub const MAX_ADDRESS_BYTES: usize = 254;
/// The longest name, in characters (Unicode scalar values).
pub const MAX_NAME_CHARS: usize = 100;
/// The longest list name, consent version and source, in bytes.
pub const MAX_LABEL_BYTES: usize = 64;

/// One checked subscribe request. Deliberately without `Debug` and `Clone`:
/// it holds an address and a name.
pub struct Subscription {
    pub(crate) list: String,
    pub(crate) address: String,
    pub(crate) mailbox: String,
    pub(crate) name: Option<String>,
    pub(crate) source: String,
}

impl Subscription {
    /// Checks the input of a subscribe.
    ///
    /// - `list`: the name of the list, 1 to [`MAX_LABEL_BYTES`] bytes of
    ///   `[a-z0-9._-]`, for example `news`.
    /// - `address`: the address that the visitor typed. It is stored in
    ///   lowercase, and only when `mail-delivery` accepts it as a recipient
    ///   (a canonical address on a real domain). Its inbox
    ///   ([`Self::mailbox`]) is the key of the row: every alias of one
    ///   inbox is one subscriber.
    /// - `name`: optional. White space at both ends is removed; an empty
    ///   name is no name. At most [`MAX_NAME_CHARS`] characters, and the
    ///   rule for display text of `mail-delivery`. It is only a suggestion:
    ///   the confirm page shows it in a field, and the person who has the
    ///   inbox decides the name that the row keeps ([`Consent`]).
    /// - `source`: where the form is, for example `footer`: 1 to
    ///   [`MAX_LABEL_BYTES`] bytes of `[A-Za-z0-9._:-]`. A **constant of the
    ///   app** for each form, never a value of the form: a hidden field is
    ///   visitor input.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidList`], [`Error::InvalidAddress`],
    /// [`Error::InvalidName`] or [`Error::InvalidLabel`]. The error holds no
    /// value.
    pub fn new(list: &str, address: &str, name: Option<&str>, source: &str) -> Result<Self, Error> {
        check_list(list)?;
        let address = check_address(address)?;
        let mailbox = mailbox(&address)?;
        let name = check_name(name)?;
        if !label(source) {
            return Err(Error::InvalidLabel);
        }
        Ok(Self {
            list: list.to_owned(),
            address,
            mailbox,
            name,
            source: source.to_owned(),
        })
    }

    /// The address in lowercase, as stored: the recipient of the
    /// confirmation email.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The inbox of the address, the key of the row in a list: the address
    /// in lowercase without a `+tag`; for `gmail.com` and `googlemail.com`
    /// also without dots, and as `gmail.com`. For example
    /// `A.Na+news@GoogleMail.com` is `ana@gmail.com`.
    pub fn mailbox(&self) -> &str {
        &self.mailbox
    }

    /// The list name.
    pub fn list(&self) -> &str {
        &self.list
    }
}

/// What the person who has the inbox chose on the confirm page: the name
/// and the version of the consent text that the page showed. The confirm
/// writes both ([`crate::sql::confirm`]), so a stranger who typed the
/// address decides neither. Deliberately without `Debug` and `Clone`: it
/// holds a name.
pub struct Consent {
    pub(crate) name: Option<String>,
    pub(crate) version: String,
}

impl Consent {
    /// Checks the fields of the confirm `POST`.
    ///
    /// - `name`: the value of the name field of the confirm page, with the
    ///   rules of [`Subscription::new`]; empty is no name.
    /// - `version`: the version of the consent text that the confirm page
    ///   showed, for example `2026-12-v1`: a constant of the app, never a
    ///   form value. 1 to [`MAX_LABEL_BYTES`] bytes of `[A-Za-z0-9._:-]`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidName`] or [`Error::InvalidLabel`]. The error holds no
    /// value.
    pub fn new(name: Option<&str>, version: &str) -> Result<Self, Error> {
        let name = check_name(name)?;
        if !label(version) {
            return Err(Error::InvalidLabel);
        }
        Ok(Self {
            name,
            version: version.to_owned(),
        })
    }
}

/// `Ok` when `list` is 1 to [`MAX_LABEL_BYTES`] bytes of `[a-z0-9._-]`.
pub(crate) fn check_list(list: &str) -> Result<(), Error> {
    let valid = (1..=MAX_LABEL_BYTES).contains(&list.len())
        && list
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b));
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidList)
    }
}

/// The address in lowercase, when `mail-delivery` accepts it as a
/// recipient. The same way as `forms` checks an email field.
pub(crate) fn check_address(address: &str) -> Result<String, Error> {
    let lower = address.trim().to_ascii_lowercase();
    if lower.len() > MAX_ADDRESS_BYTES {
        return Err(Error::InvalidAddress);
    }
    match mail_delivery::Message::new("newsletter-check", lower.as_str(), "check", "check", None) {
        Ok(_) => Ok(lower),
        Err(_) => Err(Error::InvalidAddress),
    }
}

/// The inbox of a checked lowercase `address` (see
/// [`Subscription::mailbox`]).
///
/// # Errors
///
/// [`Error::InvalidAddress`] when the local part is empty after the removal
/// of the `+tag`, for example `+news@example.com`.
pub(crate) fn mailbox(address: &str) -> Result<String, Error> {
    let (local, domain) = address.rsplit_once('@').ok_or(Error::InvalidAddress)?;
    let local = local.split_once('+').map_or(local, |(base, _)| base);
    let (local, domain) = if domain == "gmail.com" || domain == "googlemail.com" {
        (local.replace('.', ""), "gmail.com")
    } else {
        (local.to_owned(), domain)
    };
    if local.is_empty() {
        return Err(Error::InvalidAddress);
    }
    Ok(format!("{local}@{domain}"))
}

fn check_name(name: Option<&str>) -> Result<Option<String>, Error> {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
        return Ok(None);
    };
    if name.chars().count() > MAX_NAME_CHARS || !mail_delivery::is_display_text(name) {
        return Err(Error::InvalidName);
    }
    Ok(Some(name.to_owned()))
}

fn label(value: &str) -> bool {
    (1..=MAX_LABEL_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}
