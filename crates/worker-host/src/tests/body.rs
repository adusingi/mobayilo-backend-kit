#![allow(clippy::unwrap_used)]

use super::read;
use futures_util::{FutureExt, stream};
use std::cell::Cell;

/// Reads chunks of these sizes: the length of the result, and how many
/// chunks were asked for.
fn run(sizes: &[usize], limit: usize) -> (usize, usize) {
    let asked = Cell::new(0);
    let chunks = stream::iter(sizes.iter().map(|size| {
        asked.set(asked.get() + 1);
        Ok::<_, ()>(vec![b'x'; *size])
    }));
    let body = read(chunks, limit).now_or_never().unwrap().unwrap();
    (body.len(), asked.get())
}

#[test]
fn a_body_up_to_the_limit_is_whole() {
    assert_eq!(run(&[], 10), (0, 0));
    assert_eq!(run(&[4, 0, 6], 10), (10, 3));
}

#[test]
fn a_larger_body_stops_after_the_chunk_that_passes_the_limit() {
    assert_eq!(run(&[6, 5, 1_000, 1_000], 10), (11, 2));
    // The first part is exactly the limit: 10 bytes here would look whole.
    assert_eq!(run(&[10, 5], 10), (11, 2));
}

#[test]
fn one_large_chunk_is_cut() {
    assert_eq!(run(&[1_000], 10), (11, 1));
}

#[test]
fn the_bytes_keep_their_order() {
    let chunks = [b"ab".to_vec(), b"cd".to_vec()].map(Ok::<_, ()>);
    let body = read(stream::iter(chunks), 9).now_or_never().unwrap();
    assert_eq!(body.unwrap(), b"abcd");
}

#[test]
fn a_failed_read_is_an_error_and_not_a_short_body() {
    let chunks = [Ok(vec![1]), Err("lost")];
    let body = read(stream::iter(chunks), 9).now_or_never().unwrap();
    assert_eq!(body, Err("lost"));
}
