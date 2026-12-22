---
type: Guide
title: "passwordless-auth: risks you accept"
description: The risks that remain with passwordless-auth after its reviews, with numbers — code guessing, the code denial, mail bombing, the mail bill, bearer links, the host's part, and the network limit.
tags: [rust, auth, passwordless, risks]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T18:07:49+09:00" }
---

# Risks you accept

Part of the [passwordless-auth README](../README.md). The bounds behind the numbers are in
[bounds.md](bounds.md).

These risks remain after the reviews (the last: review 20) and their fixes.

1. **A code can be guessed.** With the defaults an attacker of any size takes over at
   most about 0.12 accounts a day on average (see [bounds.md](bounds.md)). Use
   `CodePolicy::LinkOnly` if that is too much.
2. **An attack turns codes off for everyone, for as long as it runs.** About 1 000
   code mails in an hour use the app ration (about 100 clients and 334 addresses, in
   at least 5 networks); about 480 clients and 8 000 addresses a day, in at least 120
   networks, keep it used up. Since 0.3.0 one network (an IPv6 /48, or one IPv4
   address) causes at most 200 emails a day, so the attack needs 120 networks a day,
   not one /48 with its 65 536 clients. A sign-up form gives the addresses for free. Meanwhile every
   user gets a link-only email. The link still signs them in, but users whose mail
   scanner submits the confirm form cannot sign in until the attack stops.
3. **Mail bombing and lockout.** About 50 requests from 5 or more clients block new
   emails to one address for a day, and K clients block K addresses a day. Each of
   those emails holds a working link for its owner.
4. **No limit counts all emails of the app.** Each client may cause 50 emails a day and
   each network 200, so K networks cause up to 200 · K emails a day (one /48: 200, was
   3.3 million before 0.3.0; one IPv4 address: 50, its client limit binds first). The
   application pays for them in its mail bill and its sender reputation. Put a rate
   limit per client in front of the sign-in route (for example a Cloudflare rate
   limiting rule per IP and per IPv6 /48).
5. **A link is a bearer credential** until it expires, after one click on the confirm
   page, in any browser. Logs, mail scanners and forwarding expose it. A user who
   presses "Sign in" on a page for an address that is not theirs, by a trick or by
   mistake, is signed in to that account.
6. **The host must do its part.** The crate cannot check that the host renders the
   confirm page as described, sends its headers, passes the real method and raw
   request parts, checks the origin of forms and logs no secret.
7. **The send decision trusts its input.** `IssuedChallenge::decide` believes the rows that
   the host passes. A host that skips the issue batch mails without limit (the
   secrets then cannot sign in).
8. **The reservation marker stops mistakes, not forgery.** A host that copies the
   bound marker into a forged row gets around it. A SQLite host that rolls back a
   reservation gets the attempt back (D1 cannot).
9. **Clocks differ** by a few seconds between the Worker and the database at the
   edges of an expiry.
10. **Confirm cookies fill the cookie jar.** Each opened link sets its own confirm
    cookie for the life of its challenge. An attacker who sends a victim's browser
    to many of his links (about 18 clients for 180 links an hour) can fill the jar
    of the site: the browser drops old cookies, or the `Cookie` header grows past
    `MAX_COOKIE_HEADER_BYTES` and the confirm `POST` is refused. Either can sign the
    victim out or stop the sign-in until those challenges end.

11. **An attacker with four /64 clients of one /48 can stop the sign-in emails of that
    whole /48 for a day.** One client cannot: it sends at most 50 a day. With the
    defaults (10 an hour and 50 a day per client, 200 a day per network) an attacker
    with 4 /64 clients of one /48 uses the 200 emails in 5 hours, and with 20 of them
    in one hour (20 · 10). Then every other user of that /48 gets no sign-in email
    until the oldest of those sends is 24 hours old, and 200 sends a day keep it so.
    Where a provider gives each customer a /48 or /56, the attacker blocks only its own
    network; where many customers share one /48 (some mobile and home providers give
    each customer only a /64), it blocks all of them. One IPv4 address cannot do it:
    its client limit (50) binds before the network limit. The refusal is the same
    neutral reply as for every limit, so it does not say which limit refused, and
    shows no address. It shows one number: a client of the network that sends until
    it is refused learns how many sign-in emails the network caused in the last 24
    hours, but only when that count is 150 to 200 (one client sends at most 50 a day;
    k clients learn any count of at least 200 − 50 · k). A host with users on shared
    /48 networks sets `with_network_per_day` higher.
