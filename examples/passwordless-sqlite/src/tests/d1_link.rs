//! The D1 model of the link path (review 08, A1 and N2), as honest as the
//! one of the code path: no interactive transaction; each step runs exactly
//! one unit (one statement, the pure comparison, or one batch); a seeded
//! scheduler interleaves the requests between units.
//!
//! The owner asked from her browser and holds the code and the link.
//! Strangers hold only her challenge id: each tries to open the confirm
//! page. Tamperers hold a valid confirm page of her link (so they replace
//! her nonce) and post a wrong token. Forgers replay, cross-site, the
//! fields of the attacker's own link, without the attacker's cookie.

use super::d1_model::lcg;
use super::*;
use crate::redeem::reserved_row;
use crate::store::bound;
use crate::{ConfirmPage, run_batch};
use passwordless_auth::sql::{self, LinkConfirmation, SessionRotation};
use passwordless_auth::{ConsumeProposal, Reservation, Verdict, evaluate, session_digest};
use std::cell::OnceCell;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    OwnerCode,
    OwnerLink,
    Stranger,
    Tamperer,
    Forger,
}

enum Stage<'a> {
    Open,
    Post,
    Compare(Reservation<'a>),
    Redeem(ConsumeProposal),
    Done(bool),
}

/// What the requests share; the cells are filled by the units that the
/// requests run, so later units can borrow them.
struct World<'a> {
    owner: &'a Issued,
    attacker: &'a Issued,
    attacker_page: &'a ConfirmPage,
    owner_pending: [u8; 32],
    wrong_token: String,
    pages: Vec<OnceCell<ConfirmPage>>,
    posts: Vec<OnceCell<LinkConfirmation>>,
}

#[derive(Default)]
struct Tally {
    owner_code: usize,
    owner_link: usize,
    attacker: usize,
}

async fn step<'a>(
    pool: &SqlitePool,
    world: &'a World<'a>,
    (index, kind): (usize, Kind),
    stage: Stage<'a>,
    tally: &mut Tally,
) -> Stage<'a> {
    let now = now_unix_seconds();
    match stage {
        Stage::Open => {
            let id = world.owner.record.identifier();
            let token = match kind {
                Kind::Stranger => &world.wrong_token,
                _ => world.owner.secrets.link_token(),
            };
            match open_page(pool, id, token).await {
                Some(page) => {
                    let _ = world.pages[index].set(page);
                    Stage::Post
                }
                None => Stage::Done(false),
            }
        }
        Stage::Post => {
            let reserve = if kind == Kind::OwnerCode {
                let code = world.owner.secrets.code().unwrap();
                sql::reserve_code("app-a", "sign-in", &world.owner_pending, code, now)
            } else {
                let post = world.posts[index].get_or_init(|| post(world, index, kind));
                sql::reserve_link("app-a", "sign-in", post, now)
            }
            .unwrap();
            let row = bound(reserve.statement())
                .fetch_optional(pool)
                .await
                .unwrap();
            match row.and_then(|row| reserved_row(&row)) {
                Some(row) => Stage::Compare(reserve.reserved(row).unwrap()),
                None => Stage::Done(false),
            }
        }
        Stage::Compare(reservation) => {
            *match kind {
                Kind::OwnerCode => &mut tally.owner_code,
                Kind::OwnerLink | Kind::Stranger | Kind::Tamperer => &mut tally.owner_link,
                Kind::Forger => &mut tally.attacker,
            } += 1;
            match evaluate(&keys(), reservation, now) {
                Verdict::Proven(proposal) => Stage::Redeem(proposal),
                Verdict::Refused => Stage::Done(false),
            }
        }
        Stage::Redeem(proposal) => {
            let digest = session_digest(&random_hex().unwrap());
            let rotation = SessionRotation {
                new_token_digest: &digest,
                new_csrf_state: &[1; 32],
                lifetime: ten_minutes(),
            };
            let batch = sql::redeem(proposal, &rotation);
            let changes = run_batch(pool, &batch.statements()).await;
            Stage::Done(changes.is_ok_and(|changes| changes[0] == 1))
        }
        done @ Stage::Done(_) => done,
    }
}

/// The confirm `POST` of one link request.
fn post(world: &World<'_>, index: usize, kind: Kind) -> LinkConfirmation {
    if kind == Kind::Forger {
        let attacker = world.attacker;
        let page = world.attacker_page;
        // Cross-site: no cookie; the form holds the attacker's own nonce.
        let token = attacker.secrets.link_token();
        let body = form(attacker, token, &page.principal, &page.nonce);
        return LinkConfirmation::from_post("POST", None, &body).unwrap();
    }
    let page = world.pages[index].get().unwrap();
    let token = match kind {
        Kind::OwnerLink => world.owner.secrets.link_token(),
        _ => &world.wrong_token,
    };
    let cookie = page.set_cookie.split(';').next().unwrap();
    let body = form(world.owner, token, &page.principal, &page.nonce);
    LinkConfirmation::from_post("POST", Some(cookie), &body).unwrap()
}

#[tokio::test]
async fn d1_link_path_strangers_and_forgers_never_reach_the_code_or_a_session() {
    let fixture = Fixture::new("d1-link").await;
    let pool = &fixture.first;
    let mut won_by_link = 0;
    for seed in 0..24_u64 {
        let owner = ask(pool, "victim@example.com", ChallengePolicy::default()).await;
        let attacker = ask(pool, "attacker@example.com", ChallengePolicy::default()).await;
        let attacker_page = confirm(pool, &attacker).await;
        let mut kinds = vec![Kind::Stranger; 30];
        kinds.extend([Kind::Tamperer; 3]);
        kinds.extend([Kind::Forger; 10]);
        let place = usize::try_from(seed).unwrap() * 7 % kinds.len();
        kinds.insert(place, Kind::OwnerLink);
        kinds.insert((place * 3 + 5) % kinds.len(), Kind::OwnerCode);
        let world = World {
            owner: &owner,
            attacker: &attacker,
            attacker_page: &attacker_page,
            owner_pending: session_digest(owner.pending.token()),
            wrong_token: "0".repeat(64),
            pages: kinds.iter().map(|_| OnceCell::new()).collect(),
            posts: kinds.iter().map(|_| OnceCell::new()).collect(),
        };
        let first = |kind: &Kind| match kind {
            Kind::OwnerLink | Kind::Stranger | Kind::Tamperer => Stage::Open,
            Kind::OwnerCode | Kind::Forger => Stage::Post,
        };
        let mut stages: Vec<Stage<'_>> = kinds.iter().map(first).collect();
        let (mut pick, mut tally) = (lcg(seed), Tally::default());
        loop {
            let alive: Vec<usize> = (0..stages.len())
                .filter(|&index| !matches!(stages[index], Stage::Done(_)))
                .collect();
            if alive.is_empty() {
                break;
            }
            let index = alive[pick(&[]) % alive.len()];
            let stage = std::mem::replace(&mut stages[index], Stage::Done(false));
            let request = (index, kinds[index]);
            stages[index] = step(pool, &world, request, stage, &mut tally).await;
        }
        let signed_in: Vec<Kind> = (0..kinds.len())
            .filter(|&index| matches!(stages[index], Stage::Done(true)))
            .map(|index| kinds[index])
            .collect();
        assert_eq!(signed_in.len(), 1, "seed {seed}: the owner signs in once");
        assert!(matches!(signed_in[0], Kind::OwnerCode | Kind::OwnerLink));
        won_by_link += usize::from(signed_in[0] == Kind::OwnerLink);
        assert!(tally.owner_link <= 5, "seed {seed}: {}", tally.owner_link);
        assert!(
            tally.owner_code <= 1,
            "seed {seed}: no one else reaches the code"
        );
        assert!(attempts(pool, &owner).await <= 1, "seed {seed}");
        assert_eq!(
            tally.attacker, 0,
            "seed {seed}: a forged POST is never compared"
        );
        assert_eq!(link_attempts(pool, &attacker).await, 0, "seed {seed}");
        assert_eq!(counts(pool, &attacker).await.0, 0, "seed {seed}");
    }
    // Both owner paths win in some interleavings, so both are exercised.
    assert!(
        (1..24).contains(&won_by_link),
        "link won {won_by_link} of 24"
    );
    let forged_sessions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM browser_sessions WHERE principal = 'attacker@example.com'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(forged_sessions, 0);
}
