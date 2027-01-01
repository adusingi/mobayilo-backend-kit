//! Reads a body without trust in its `Content-Length`.

use futures_util::{Stream, StreamExt};

/// At most `limit + 1` bytes of `chunks`. It stops as soon as the body is
/// larger than `limit`, so the rest never comes into memory. A result that
/// is longer than `limit` means "too large", and it is not the whole body.
pub(crate) async fn read<E>(
    chunks: impl Stream<Item = Result<Vec<u8>, E>>,
    limit: usize,
) -> Result<Vec<u8>, E> {
    let mut chunks = std::pin::pin!(chunks);
    let mut body = Vec::new();
    while body.len() <= limit {
        let Some(chunk) = chunks.next().await else {
            break;
        };
        let chunk = chunk?;
        let room = limit + 1 - body.len();
        body.extend_from_slice(&chunk[..chunk.len().min(room)]);
    }
    Ok(body)
}

#[cfg(test)]
#[path = "tests/body.rs"]
mod tests;
