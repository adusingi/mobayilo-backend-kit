//! The test kit of the integration tests: a fake counter that records its
//! calls, and an executor for futures that never wait.

use rate_limit::{Count, Counter, Key, Level};
use std::cell::RefCell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Runs a future that never waits (the fake counter and lookups are ready).
pub fn run<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the fake counter never waits"),
    }
}

/// Answers per level name, and the calls as `(level, key)`.
#[derive(Default)]
pub struct Fake {
    answers: Vec<(&'static str, Count)>,
    calls: RefCell<Vec<(&'static str, String)>>,
}

impl Fake {
    pub fn answering(answers: &[(&'static str, Count)]) -> Self {
        Self {
            answers: answers.to_vec(),
            ..Self::default()
        }
    }

    pub fn calls(&self) -> Vec<(&'static str, String)> {
        self.calls.borrow().clone()
    }
}

impl Counter for Fake {
    async fn count(&self, level: &Level, key: Key<'_>) -> Count {
        self.calls
            .borrow_mut()
            .push((level.name(), key.as_str().to_owned()));
        self.answers
            .iter()
            .find(|(name, _)| *name == level.name())
            .map_or(Count::Within, |(_, count)| *count)
    }
}
