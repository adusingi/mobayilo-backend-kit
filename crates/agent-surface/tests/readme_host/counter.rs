//! A fake of the host's rate-limit counter: it answers per level name and
//! counts everything else as within the limit.

use rate_limit::{Count, Counter, Key, Level};

/// The answers per level name.
#[derive(Default)]
pub struct Fake {
    answers: Vec<(&'static str, Count)>,
}

impl Fake {
    /// A counter that answers `Over` at the level `name`.
    pub fn over(name: &'static str) -> Self {
        Self {
            answers: vec![(name, Count::Over)],
        }
    }
}

impl Counter for Fake {
    async fn count(&self, level: &Level, _key: Key<'_>) -> Count {
        self.answers
            .iter()
            .find(|(name, _)| *name == level.name())
            .map_or(Count::Within, |(_, count)| *count)
    }
}
