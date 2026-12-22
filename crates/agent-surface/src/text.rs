//! Text from the host, the registry or the caller, made safe for the place
//! where it goes. Each rule lives here once.

/// `value` without control characters (C0, DEL and C1: CR, LF, NUL, tab
/// and the rest), so that a header value can never split a response or
/// start a new header. [`Response::header`](crate::Response::header) runs
/// every value through it.
pub(crate) fn header_value(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}
