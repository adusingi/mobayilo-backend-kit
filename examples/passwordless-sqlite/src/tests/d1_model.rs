//! H1: parallel guesses on D1. The model is honest about D1: there is no
//! interactive transaction; each statement or `batch` is one atomic unit;
//! many logical requests interleave between units. Each request is a state
//! machine, and each step runs exactly one unit (or the pure comparison).
//! The scheduler chooses which request takes the next step.

use super::*;
use crate::redeem::reserved_row;
use crate::run_batch;
use crate::store::bound;
use passwordless_auth::sql::{self, Reserve, SessionRotation};
use passwordless_auth::{ConsumeProposal, Reservation, Verdict, evaluate, session_digest};

/// Every reply a caller can observe.
#[derive(Debug, PartialEq, Eq)]
enum Reply {
    Refused,
    Authenticated,
}

enum Stage<'a> {
    Reserve(Reserve<'a>),
    Compare(Reservation<'a>),
    Redeem(ConsumeProposal),
    Done(Reply),
}

struct Run {
    comparisons: usize,
    replies: Vec<Reply>,
}

/// One guess: the code and the pending cookie it is sent with.
struct Guess {
    code: String,
    cookie: [u8; 32],
}

/// Takes one step of one request: at most one D1 unit.
async fn step<'a>(pool: &SqlitePool, stage: Stage<'a>, comparisons: &mut usize) -> Stage<'a> {
    match stage {
        Stage::Reserve(reserve) => {
            let row = bound(reserve.statement())
                .fetch_optional(pool)
                .await
                .unwrap();
            match row.and_then(|row| reserved_row(&row)) {
                Some(row) => Stage::Compare(reserve.reserved(row).unwrap()),
                None => Stage::Done(Reply::Refused),
            }
        }
        Stage::Compare(reservation) => {
            *comparisons += 1;
            match evaluate(&keys(), reservation, now_unix_seconds()) {
                Verdict::Proven(proposal) => Stage::Redeem(proposal),
                Verdict::Refused => Stage::Done(Reply::Refused),
            }
        }
        Stage::Redeem(proposal) => {
            let digest = session_digest(&random_hex().unwrap());
            let rotation = SessionRotation {
                new_token_digest: &digest,
                new_csrf_state: &[1; 32],
                requested_expires_at: now_unix_seconds() + 600,
            };
            let changes = run_batch(pool, &sql::redeem(proposal, &rotation).statements()).await;
            match changes.ok().and_then(|changes| changes.first().copied()) {
                Some(1) => Stage::Done(Reply::Authenticated),
                _ => Stage::Done(Reply::Refused),
            }
        }
        done @ Stage::Done(_) => done,
    }
}

/// How far a request is: 0 before its reservation, 1 before its
/// comparison, 2 before its redeem batch.
fn rank(stage: &Stage<'_>) -> usize {
    match stage {
        Stage::Reserve(_) => 0,
        Stage::Compare(_) => 1,
        Stage::Redeem(_) | Stage::Done(_) => 2,
    }
}

/// Runs every guess to the end. `pick(ranks)` gets the rank of each request
/// that is not done and chooses which of them takes the next step.
async fn run(pool: &SqlitePool, guesses: &[Guess], mut pick: impl FnMut(&[usize]) -> usize) -> Run {
    let now = now_unix_seconds();
    let mut stages: Vec<Option<Stage<'_>>> = guesses
        .iter()
        .map(|guess| {
            let reserve = sql::reserve_code("app-a", "sign-in", &guess.cookie, &guess.code, now);
            Some(Stage::Reserve(reserve.unwrap()))
        })
        .collect();
    let mut comparisons = 0;
    loop {
        let alive: Vec<usize> = (0..stages.len())
            .filter(|&index| !matches!(stages[index], Some(Stage::Done(_))))
            .collect();
        if alive.is_empty() {
            break;
        }
        let ranks: Vec<usize> = alive
            .iter()
            .map(|&index| stages[index].as_ref().map_or(2, rank))
            .collect();
        let index = alive[pick(&ranks) % alive.len()];
        let stage = stages[index].take().unwrap();
        stages[index] = Some(step(pool, stage, &mut comparisons).await);
    }
    let replies = stages
        .into_iter()
        .map(|stage| match stage {
            Some(Stage::Done(reply)) => reply,
            _ => unreachable!("every request is done"),
        })
        .collect();
    Run {
        comparisons,
        replies,
    }
}

/// The attack of the review: the attacker asked for the victim's address
/// from his own browser. He sends `wrong` wrong codes with his pending
/// cookie, and the right code with a cookie that is not bound.
fn attack(issued: &Issued, wrong: usize) -> Vec<Guess> {
    let bound_cookie = session_digest(issued.pending.token());
    let mut guesses: Vec<Guess> = (0..wrong)
        .map(|offset| Guess {
            code: wrong_code(issued.secrets.code().unwrap(), offset as u32),
            cookie: bound_cookie,
        })
        .collect();
    guesses.push(Guess {
        code: issued.secrets.code().unwrap().to_owned(),
        cookie: session_digest(&random_hex().unwrap()),
    });
    guesses
}

/// A small deterministic generator (no extra dependency).
pub(super) fn lcg(seed: u64) -> impl FnMut(&[usize]) -> usize {
    let mut state = seed;
    move |_| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).unwrap()
    }
}

#[tokio::test]
async fn h1_parallel_guesses_compare_at_most_five_proofs_and_reveal_nothing() {
    let fixture = Fixture::new("h1").await;
    let issued = ask(
        &fixture.first,
        "victim@example.com",
        ChallengePolicy::default(),
    )
    .await;
    // Breadth first, the worst case for the old contract: every request
    // takes its first unit before any request takes its second.
    let least_advanced = |ranks: &[usize]| {
        let lowest = ranks.iter().min().copied().unwrap_or(0);
        ranks.iter().position(|rank| *rank == lowest).unwrap_or(0)
    };
    let result = run(&fixture.first, &attack(&issued, 999), least_advanced).await;
    assert!(result.comparisons <= 5, "compared {}", result.comparisons);
    assert_eq!(attempts(&fixture.first, &issued).await, 5);
    assert!(result.replies.iter().all(|reply| *reply == Reply::Refused));
    assert_eq!(counts(&fixture.first, &issued).await, (0, 0, 0));
    // The right code was never compared: it is not revealed, and it is dead.
    let late = crate::redeem_and_rotate(
        &fixture.first,
        &keys(),
        code(&issued, issued.secrets.code().unwrap()),
    )
    .await;
    assert!(matches!(late, crate::RedeemOutcome::Refused));
}

#[tokio::test]
async fn h1_any_interleaving_compares_at_most_the_attempt_limit() {
    let fixture = Fixture::new("h1-interleavings").await;
    for seed in 0..24_u64 {
        let issued = ask(
            &fixture.first,
            "victim@example.com",
            ChallengePolicy::default(),
        )
        .await;
        let mut guesses = attack(&issued, 60);
        // Also the right code with the bound cookie, at a seed-chosen place:
        // it signs in only if it wins one of the five slots.
        let place = usize::try_from(seed).unwrap() * 3 % guesses.len();
        guesses.insert(
            place,
            Guess {
                code: issued.secrets.code().unwrap().to_owned(),
                cookie: session_digest(issued.pending.token()),
            },
        );
        let result = run(&fixture.first, &guesses, lcg(seed)).await;
        let signed_in = result
            .replies
            .iter()
            .filter(|reply| **reply == Reply::Authenticated)
            .count();
        assert!(
            result.comparisons <= 5,
            "seed {seed}: compared {}",
            result.comparisons
        );
        assert_eq!(attempts(&fixture.first, &issued).await, 5, "seed {seed}");
        assert!(signed_in <= 1, "seed {seed}");
        let refused = result
            .replies
            .iter()
            .filter(|r| **r == Reply::Refused)
            .count();
        assert_eq!(
            refused + signed_in,
            guesses.len(),
            "seed {seed}: one refusal"
        );
    }
}
