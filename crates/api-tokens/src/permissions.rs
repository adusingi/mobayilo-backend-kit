//! The permissions of a token: a checked set of names that the product
//! chooses.

use crate::{Error, check};
use std::collections::BTreeSet;

/// The most permissions that one token can have.
pub const MAX_PERMISSIONS: usize = 32;

/// What a token may do: 0 to [`MAX_PERMISSIONS`] names that the product
/// chooses, for example `read`, `write` or `site:blog`. A name is 1 to
/// [`crate::MAX_PERMISSION_BYTES`] bytes of `a`–`z`, `0`–`9`, `-`, `_` and
/// `:`.
///
/// A name is only a name. There is no order and no wildcard: `write` does
/// not include `read`, and `site` does not include `site:blog`. Give a token
/// every name that it needs. The default is no permission.
///
/// ```
/// let may = api_tokens::Permissions::new(["write", "read"])?;
/// assert_eq!(may.as_str(), "read write");
/// assert!(may.allows("write") && !may.allows("publish"));
/// # Ok::<(), api_tokens::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Permissions(String);

impl Permissions {
    /// The set of these names, in any order; a repeated name counts once. A
    /// name of another shape, or more than [`MAX_PERMISSIONS`] different
    /// names, is [`Error::InvalidInput`].
    ///
    /// It checks the shape only. When the names come from a form, accept only
    /// the names that the product knows.
    pub fn new<N: AsRef<str>>(names: impl IntoIterator<Item = N>) -> Result<Self, Error> {
        let mut set = BTreeSet::new();
        for name in names {
            set.insert(check::permission(name.as_ref())?.to_owned());
            if set.len() > MAX_PERMISSIONS {
                return Err(Error::InvalidInput);
            }
        }
        Ok(Self(Vec::from_iter(set).join(" ")))
    }

    /// The set of a stored text (column `permissions`). Only the exact text
    /// that [`Self::as_str`] gives is read: a text with a bad name, another
    /// separator, another order or too many names gives **no** permission,
    /// not the good part of it.
    #[must_use]
    pub fn from_stored(text: &str) -> Self {
        Self::new(text.split(' '))
            .ok()
            .filter(|set| set.0 == text)
            .unwrap_or_default()
    }

    /// The stored text: the names in byte order with single spaces between
    /// them; empty for no permission.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The names, in byte order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.split_ascii_whitespace()
    }

    /// Whether the set has exactly this name.
    #[must_use]
    pub fn allows(&self, name: &str) -> bool {
        self.names().any(|own| own == name)
    }

    /// Whether the set has no name.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
