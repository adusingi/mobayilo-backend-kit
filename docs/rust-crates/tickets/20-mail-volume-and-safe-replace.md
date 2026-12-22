---
type: Ticket
title: "20 — Network limits, a guarded key replace and the confirm page policy (0.3.0)"
description: What the first product that uses 0.2.0 found missing — a daily mail limit for a whole network, a client key for an IPv6 /48, a replace of an API key that cannot lose a race, a referrer policy that works in Chromium, and the display-text rule as a public function.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["19"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T16:59:12+09:00" }
---

# 20 — Network limits, a guarded key replace and the confirm page policy (0.3.0)

## Scope

1. **`rate-limit`: a key for the network of a client.** An IPv6 address is cut to its /48; an IPv4 address, also an IPv4-mapped one, stays whole. A client key and a network key can never be equal text. An unknown address goes to the same shared key as today.
2. **`passwordless-auth`: a daily limit for a network.** `SendLimits` and `SendSubject` count the emails of one network in the last 24 hours, in the same atomic statement as the other limits. Default: 200 a day for one network, a host can change it. The refusal is the same neutral one. A migration for existing databases, safe to apply to a table with rows; old rows have no network and count for none.
3. **`api-tokens`: a guarded replace.** A create that revokes the active keys and inserts the new one only while the newest active key is the one that the user saw (or none). Else it inserts nothing and revokes nothing. One batch, correct when two run at the same time.
4. **`passwordless-auth` README and starter: the confirm page.** `Referrer-Policy: no-referrer` makes Chromium send `Origin: null` on the form `POST`, and `request_is_same_origin` then refuses it. The value is `strict-origin`: the `Referer` is only the origin, and `Origin` stays. It applies to every answer of the sign-in paths, error pages too. The starter gets a browser test of the code and the link in Chromium, because curl did not find this.
5. **`mail-delivery`: the display-text rule as public functions**: check a text, and clean a text (remove what the rule refuses, limit the length).
6. Version 0.3.0, CHANGELOG of each changed crate with the steps for a host that uses 0.2.0, READMEs, and the starter.

## Done when

- [ ] Each point has a test that failed before it
- [ ] Two creates and two sends at the same time are tested on real SQLite
- [ ] The migration is tested on a database of 0.2.0 with rows
- [ ] All gates pass, and the starter end-to-end and browser tests
- [ ] A fresh agent reviewed the send limit and the guarded replace, and the fixes
