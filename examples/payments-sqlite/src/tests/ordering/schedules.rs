//! Schedules of the ordering proof: every order (or a fixed random sample)
//! of Stripe's changes and of the steps of each delivery.

/// One step of a schedule.
#[derive(Clone, Copy, Debug)]
pub(super) enum Step {
    /// Stripe moves to the next state of the timeline.
    Change,
    /// Delivery `d` starts: it verifies and reads the host's rows.
    Start(usize),
    /// Stripe answers the fetch of delivery `d` with its state now.
    Fetch(usize),
    /// The answer reaches delivery `d`, which runs its batch.
    Finish(usize),
}

/// The steps that may run next: the next change, and the next step of
/// each delivery; delivery `d` starts only after the change that sent its
/// event (`sent[d]` changes done).
fn enabled(changes: usize, sent: &[usize], done: usize, at: &[u8]) -> Vec<Step> {
    let mut steps = Vec::new();
    if done < changes {
        steps.push(Step::Change);
    }
    for (delivery, step) in at.iter().enumerate() {
        steps.push(match step {
            0 if done >= sent[delivery] => Step::Start(delivery),
            1 => Step::Fetch(delivery),
            2 => Step::Finish(delivery),
            _ => continue,
        });
    }
    steps
}

/// Applies a step to the progress counters.
fn advance(step: Step, done: &mut usize, at: &mut [u8]) {
    match step {
        Step::Change => *done += 1,
        Step::Start(d) | Step::Fetch(d) | Step::Finish(d) => at[d] += 1,
    }
}

/// Every schedule.
pub(super) fn schedules(changes: usize, sent: &[usize]) -> Vec<Vec<Step>> {
    let mut out = Vec::new();
    let mut stack = vec![(0, vec![0_u8; sent.len()], Vec::new())];
    while let Some((done, at, path)) = stack.pop() {
        let next = enabled(changes, sent, done, &at);
        if next.is_empty() {
            out.push(path);
            continue;
        }
        for step in next {
            let (mut done, mut at, mut path) = (done, at.clone(), path.clone());
            advance(step, &mut done, &mut at);
            path.push(step);
            stack.push((done, at, path));
        }
    }
    out
}

/// `count` random schedules (a fixed seed, so every run is the same), for
/// scenarios with too many schedules to run them all.
pub(super) fn sampled(changes: usize, sent: &[usize], count: usize) -> Vec<Vec<Step>> {
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut out = Vec::new();
    for _ in 0..count {
        let (mut done, mut at, mut path) = (0, vec![0_u8; sent.len()], Vec::new());
        loop {
            let next = enabled(changes, sent, done, &at);
            if next.is_empty() {
                break;
            }
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let step = next[usize::try_from(seed % next.len() as u64).unwrap()];
            advance(step, &mut done, &mut at);
            path.push(step);
        }
        out.push(path);
    }
    out
}
