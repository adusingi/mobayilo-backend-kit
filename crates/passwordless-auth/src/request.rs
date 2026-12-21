//! Parsing of the raw request parts of the link confirm flow (review 10,
//! finding L3): the query string of the `GET`, the form body of the `POST`
//! (`application/x-www-form-urlencoded`) and the `Cookie` header. The crate
//! reads them itself, so a host cannot take a value from the wrong place by
//! accident.

/// The decoded values of `names` in a query string or form body, in the
/// order of `names`. `None` when a name is missing or repeated, or a value
/// is not valid percent-encoded UTF-8. Other names are ignored.
pub(crate) fn fields<const N: usize>(encoded: &str, names: [&str; N]) -> Option<[String; N]> {
    let mut found: [Option<String>; N] = std::array::from_fn(|_| None);
    let encoded = encoded.strip_prefix('?').unwrap_or(encoded);
    for pair in encoded.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let name = decode(name)?;
        if let Some(index) = names.iter().position(|wanted| *wanted == name) {
            if found[index].is_some() {
                return None;
            }
            found[index] = Some(decode(value)?);
        }
    }
    let values: Vec<String> = found.into_iter().collect::<Option<_>>()?;
    values.try_into().ok()
}

/// Percent-decoding of one form component: `+` is a space, `%XX` a byte.
fn decode(component: &str) -> Option<String> {
    let bytes = component.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' => {
                let high = hex_digit(*bytes.get(index + 1)?)?;
                let low = hex_digit(*bytes.get(index + 2)?)?;
                decoded.push((high << 4) | low);
                index += 2;
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8(decoded).ok()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// True when `body` holds only the bytes that a browser's
/// `application/x-www-form-urlencoded` serializer sends: letters, digits,
/// `*-._`, `+` for a space, `%XX`, `&` and `=` (review 12, N1). A raw `;`,
/// space, CR or LF means another encoding (for example `text/plain`).
pub(crate) fn urlencoded(body: &str) -> bool {
    body.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"*-._+%&=".contains(&byte))
}

/// The value of the one cookie called `name` in a raw `Cookie` request
/// header (`a=1; b=2`). `None` when it is absent or present more than once
/// (an ambiguous header binds nothing), or when the header holds a control
/// byte such as CR or LF, which a browser's `Cookie` header never holds
/// (review 12, N1).
pub(crate) fn cookie<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    if header.bytes().any(|byte| byte.is_ascii_control()) {
        return None;
    }
    let mut values = header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .filter(|(found, _)| *found == name)
        .map(|(_, value)| value.trim());
    let value = values.next()?;
    values.next().is_none().then_some(value)
}
