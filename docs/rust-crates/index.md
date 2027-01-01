---
okf_version: "0.3"
title: Shared Rust crates
description: Map, tickets, reviews, decisions and log for the shared backend crates of mobayilo-backend-kit.
---

# Shared Rust crates

* [Map: shared Rust crates](map.md) - Why and how the shared backend crates are built, verified and published, with decisions, quality gates and ticket order.
* [Decisions taken for the owner on 2026-12-22](decisions.md) - The design decisions that the CTO session took while the owner was away, with the reason and the effect of each one, confirmed by the owner.
* [Command line guide](cli-guide.md) - The rules that cli-base and agent-cli follow.

## Tickets

* [01 — Import the software-factory crates](tickets/01-import-factory-crates.md) - Join the software-factory crate lines into one Cargo workspace under crates/ and prove that they build and pass tests, native and wasm32.
* [02 — mail-delivery to the stack rule](tickets/02-mail-delivery.md) - ZeptoMail default endpoint, Mailpit HTTP transport and a Worker transport for mail-delivery.
* [03 — passwordless-auth for Workers](tickets/03-passwordless-auth-workers.md) - Make passwordless-auth build and run on Cloudflare Workers with a D1 and SQLite storage contract.
* [04 — Independent security review](tickets/04-security-review.md) - A fresh reviewer checks every crate against the security gate before the owner accepts it.
* [05 — Example Worker and measurements](tickets/05-example-worker.md) - One example Worker that uses all crates together, with CPU time and Wasm size recorded.
* [06 — Backend page on the design-system site](tickets/06-site-backend-pages.md) - One public page on the design-system website that presents the backend crates and links to this repository.
* [07 — Workspace baseline: dependencies, lints, licence, public-repo hygiene](tickets/07-workspace-baseline.md) - Make the imported workspace pass every mechanical gate before feature work starts.
* [08 — Fix the security review findings in sign-in and mail](tickets/08-auth-review-fixes.md) - Close findings H1, M1, L1–L4 and the notes of the auth and mail security review.
* [09 — Fix the security review findings in the Stripe crates](tickets/09-payments-review-fixes.md) - Close findings H1, H2, M1–M4, L1–L6 and the notes of the payments security review, and add a reference D1/SQLite adapter.
* [10 — Fix the second-round review findings in sign-in](tickets/10-auth-recheck-fixes.md) - Close findings A1–A5 and the notes of the second-round sign-in review.
* [11 — Fix the second-round review findings in the Stripe crates](tickets/11-payments-recheck-fixes.md) - Close findings R-M1, R-M2, R-M3, R-L1–R-L3 and the notes of the second-round payments review.
* [12 — Sign-in hardening after the third review](tickets/12-auth-hardening.md) - Close findings M1, L1–L4 and the notes of the third-round sign-in review, then freeze the contract for the first release.
* [13 — Stripe crates hardening after the third review](tickets/13-payments-hardening.md) - Close findings P-M1, P-M2, P-L1–P-L3 and the notes of the third-round payments review, then freeze the contract for the first release.
* [14 — Final fixes after the acceptance reviews](tickets/14-final-polish.md) - Close finding F1 of the final payments review and the small findings of both final reviews, and complete the "Risks you accept" lists.
* [15 — agent-surface: one tool registry, every agent interface](tickets/15-agent-surface.md) - A crate where each tool is defined once, with REST, OpenAPI, MCP, UTCP, A2A card and llms.txt generated from it.
* [16 — api-tokens: make, check, list and revoke API keys](tickets/16-api-tokens.md) - A crate for API keys with a readable prefix, stored only as a digest, with the D1 and SQLite storage contract.
* [17 — rate-limit: limits per caller with a pluggable counter](tickets/17-rate-limit.md) - A small crate with the rules for anonymous and token callers, the client address and one refusal, with the counter outside the crate.
* [18 — Link-only email, reply-to and sender name](tickets/18-mail-gaps.md) - Close the known gaps of v0.1.0 in passwordless-email and mail-delivery.
* [19 — Independent review and release 0.2.0](tickets/19-review-v0-2-0.md) - A fresh agent attacks the new crates, the fixes get a second review, and the owner approves the tag.
* [20 — Network limits, a guarded key replace and the confirm page policy (0.3.0)](tickets/20-mail-volume-and-safe-replace.md) - What the first product that uses 0.2.0 found missing — a daily mail limit for a whole network, a client key for an IPv6 /48, a replace of an API key that cannot lose a race, a referrer policy that works in Chromium, and the display-text rule as a public function.
* [21 — forms: public forms with spam protection](tickets/21-forms.md) - A crate for contact and feedback forms — fields checked by one definition, a form in accessible HTML, and spam protection in layers that needs no account at another service.
* [22 — forms: a checkbox field](tickets/22-forms-checkbox.md) - One checkbox in a form, for example "I agree to receive updates", checked and written as HTML by the same definition as the other fields.
* [23 — newsletter: a list with confirmation and unsubscribe](tickets/23-newsletter.md) - A crate for the subscribers of a newsletter — a list in D1 or SQLite, a confirmation by email (double opt-in), and unsubscribe links that work for a mail client and for a person.
* [24 — newsletter in the starter, and review of tickets 22 and 23](tickets/24-newsletter-starter-review.md) - A newsletter page in the example Worker with every step on D1, an end-to-end test, and an independent review of the checkbox and the newsletter crate.
* [25 — agent-surface: tools callable by A2A messages](tickets/25-agent-surface-a2a.md) - One more view of the registry, at /a2a — an A2A 1.0 message names a tool and its input, and the answer is a finished task with the result; nothing is stored.
* [26 — cli-base: what every command line needs](tickets/26-cli-base.md) - A connection crate for command lines - output for people and JSON, errors with a hint, one list of exit codes, the token in the keychain, login, status, doctor, questions, and a description of the program for agents.
* [27 — agent-cli: the command line of a tool registry](tickets/27-agent-cli.md) - A connection crate that makes one command for each tool of an agent-surface registry, on top of cli-base.
* [28 — worker-host: the connections of a Worker](tickets/28-worker-host.md) - A connection crate for Cloudflare Workers - D1, the rate-limit binding, requests, responses and mail, once for all logic crates.
* [29 — api-tokens: permissions on a token](tickets/29-token-permissions.md) - A token can hold a list of permission names of the product, checked before a tool runs, with a migration that gives old tokens no permission.
* [30 — agent-activity: who did what, and when](tickets/30-agent-activity.md) - A logic crate that keeps a record of the actions of agents in D1 or SQLite, for a page that the owner can read.
* [31 — Independent review and release 0.7.0](tickets/31-review-v0-7-0.md) - A fresh agent attacks the new crates and the changes, the findings are fixed, and the owner approves the tag.

## Reviews

* [Security review 04: passwordless-auth, mail-delivery, passwordless-email, passwordless-sqlite](reviews/04-auth-mail.md) - Independent adversarial review of the sign-in and mail crates against map decisions D2, D3, D7 and the security gate, with reproductions.
* [04 — Security review: stripe-protocol, topup-payments, subscription-payments](reviews/04-payments.md) - Independent adversarial review of the three Stripe payment crates on feat/rust-crates-integration, with verdicts, reproduced findings and the checks that passed.
* [Security review 08: second-round attack on the ticket 08 fixes (passwordless-auth, passwordless-sqlite, mail-delivery selection)](reviews/08-auth-recheck.md) - Independent re-check of findings H1, M1, L1, L3 and L4 of review 04 after ticket 08, and a hunt for new problems in the reservation redesign, with reproductions.
* [09 — Second-round security review of the payment crates](reviews/09-payments-recheck.md) - Adversarial recheck of the ticket-09 fixes in stripe-protocol, topup-payments, subscription-payments and payments-sqlite, with reproduced new findings and verdicts.
* [Security review 10: third-round attack on the ticket 10 redesign (passwordless-auth, passwordless-sqlite)](reviews/10-auth-recheck-2.md) - Independent re-check of findings A1–A5 of review 08 after ticket 10, focused on the link confirm flow, link-only challenges, the send typestate, the redeem clock and sign-out, with reproductions.
* [11 — Third-round security review of the payment crates](reviews/11-payments-recheck-2.md) - Adversarial recheck of the ticket-11 changes (revision ordering, PastDuePolicy, Ignored::NotTopup, operator and prune statements) in stripe-protocol, topup-payments, subscription-payments and payments-sqlite, with reproduced findings and verdicts.
* [Security review 12: final acceptance review of the ticket 12 hardening (passwordless-auth, passwordless-sqlite)](reviews/12-auth-final.md) - Independent attack on what ticket 12 changed — code rations and the app-wide cap, the crate's own request parser, session and challenge lifetimes, sign-out everywhere — with SQL-guard mutations, race probes and a verdict.
* [13 — Final acceptance review of the payment crates](reviews/13-payments-final.md) - Independent, adversarial acceptance review of the ticket-13 changes (past_due window at the database clock, held rows, opaque binding chain, receipt-only prune, stored disputes) in stripe-protocol, topup-payments, subscription-payments and payments-sqlite, with reproduced findings, mutation results and verdicts.
* [Review 20: the network limit, the guarded replace and the confirm page policy (0.3.0)](reviews/20-network-limit-and-replace.md) - Independent review of everything since v0.2.0 — the daily mail limit of a network, MIGRATION_0_3, NetworkKey, the guarded api-tokens replace, Referrer-Policy strict-origin, the public display-text functions, the query plans on local D1 with bound values, an upgrade of the 0.2.0 starter, and 25 guard mutations, with a verdict per crate.
* [Fixes of review 20 (0.3.0)](reviews/20-fixes.md) - What was corrected for each finding of review 20, with the commit and the test, and what had no second review.
* [Review 21: forms, its SQLite example and the contact page of the starter](reviews/21-forms.md) - Independent review of the new crate forms (stamp, trap, links, HTML, Turnstile reading, the guarded SQL record and the prune), examples/forms-sqlite and the contact page of examples/worker-starter, with probes on SQLite and on local D1, 24 guard mutations and a verdict per crate.
* [Fixes of review 21 (forms)](reviews/21-fixes.md) - What was corrected for each finding of review 21 (forms, forms-sqlite and the contact page of the starter), with the commit and the test that fails without the correction.
* [Review 24: newsletter, its SQLite example and the checkbox of forms](reviews/24-newsletter-checkbox.md) - Independent review of the new crate newsletter (subscribe upsert with send limits, confirm batch, signed unsubscribe links, RFC 8058 headers, the confirmation email), examples/newsletter-sqlite and the checkbox field of forms, with probes on SQLite and on local D1, 32 guard mutations and a verdict per crate.
* [Recheck 24: the fixes of review 24, the newsletter pages of the starter, and check_network](reviews/24-newsletter-recheck.md) - Independent recheck of the nine findings of review 24 in newsletter and newsletter-sqlite, of the newsletter pages, migration, cron and tests of the example Worker, and of check_network and Key::Network in rate-limit, with a model-based walk on real SQLite, timings and attacks on the local Worker, 21 guard mutations and a verdict per crate.
* [Fixes of review 24 (newsletter)](reviews/24-fixes.md) - What was corrected for each finding of review 24 in the newsletter crate and its SQLite example, with the commit and the test that fails without the correction, the local D1 measurements, and what the starter must change.
* [Review 25: agent-surface, tools callable by A2A messages](reviews/25-agent-surface-a2a.md) - Independent review of ticket 25 in agent-surface — the A2A 1.0 endpoint /a2a, the skill-call card extension, the rule for integral doubles, the JSON-RPC code moved to src/rpc/ and the testkit checks — with a byte-for-byte MCP and REST comparison against v0.5.0, the Python and JavaScript A2A SDK clients, 22 guard mutations and a verdict.
* [Fixes of review 25 (agent-surface, A2A)](reviews/25-fixes.md) - What was corrected for each finding of review 25 in agent-surface, with the commit and the test that fails without the correction, a comparison of MCP and REST with v0.5.0, and the Wasm size and time per call.
