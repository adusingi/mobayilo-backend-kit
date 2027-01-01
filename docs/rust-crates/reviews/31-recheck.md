---
type: Review
title: "Recheck 31: the corrections of review 31 (0.7.0)"
description: Independent second check of the corrections of review 31 before 0.7.0, server side and command line side — the proofs of the Medium findings repeated, 34 guard mutations, the slow body on the local Workers runtime, an update from 0.6.0 by the text, new findings and a verdict for each crate.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:17:55+09:00" }
---

# Recheck 31: the corrections of review 31

Commit `a0c5772`, compared with `d9ec709`. Scope: only the corrections of
[the server side](31-server.md) and [the command line side](31-command-line.md), as
[the record of the fixes](31-fixes.md) lists them, in `agent-surface`, `api-tokens`, `worker-host`,
`agent-activity`, `cli-base`, `agent-cli` and `examples/agent-worker`. I wrote none of this code.

Method: I read the two reviews, the fixes, the guide and the diff. Then I worked in copies outside the
repository: throwaway tests with the fake computer and a local server, one script with SQLite, parts of
the e2e script, and changed guards. "Run" means that a command gave the result. "Reasoning" means that
I followed the code and did not run it. The keychain of the computer was not used.

| Command | Result |
| --- | --- |
| `cargo test --all-features` for the six crates and `agent-worker` | Pass |
| `examples/agent-worker/scripts/e2e.py steps requests slow` | 12 checks pass |
| `python3 site/build.py` | Pass |

The lead session ran the full gates on this commit. I did not repeat the others.

## Verdict

**Every finding is closed, or open by a decision that is written down (C19).** No correction made a
Critical, High or Medium problem. There are 4 new Low findings and 5 Notes. R1 is the only one that I would
correct before the release: one line of code, and the README promises the opposite.

| Crate | Verdict | Reason |
| --- | --- | --- |
| `agent-surface` | **Release** | S2, S3 and C15 are closed. No new finding. |
| `api-tokens` | **Release** | S1 is closed, and the steps are correct on SQLite. |
| `worker-host` | **Release** | S3, S9, S11, N2 and N4 are closed. One Note (R5). |
| `agent-activity` | **Release** | The corrections are text, and the text agrees with the code. |
| `cli-base` | **Release after fixes** | R1: `doctor` can show the whole token. R2 and R4 can wait. |
| `agent-cli` | **Release** | C4, C10, C11 and C15 are closed. One sentence of the README is too strong (R3). |

| Severity | Number |
| --- | --- |
| Critical, High, Medium | 0 |
| Low | 4 |
| Note | 5 |

## Closed or not

### Medium findings

| Finding | State | Proof on the new code |
| --- | --- | --- |
| S1 | **Closed** | Run: the schema of 0.6.0, the migration, a token with `read`. The old lookup still finds it, as the new text says. After the revoke of the new text, it does not. |
| S2, C15 | **Closed** | Run: the four inputs of the review are `invalid_request`, each with its reason. In a command, `1` is the id, `saw` and `+5` are slugs, and `007` is an error that names 7. |
| C1 | **Closed** | Run: hearts, families, flags, keycaps, Arabic and Khmer in terminals of 10, 20, 40 and 41 columns. Exit 0 each time. |
| C2 | **Closed** | Run: a closed connection gives `answer_lost`. For this, a 500, a page with status 201 and `success: false`, the hint says to look first. One rest: R6. |
| C3 | **Closed** | Run: 200 records, one title of 20,000 characters. The answer has 27 KB and the table 30 KB. Before, it was 4 MB. |
| C4 | **Closed** | Run: the test has the tool of the review. The command is absent, and the check names `kind`, `address` and `oneOf`. |
| C5 | **Closed** | Run: with the token in the variable, the hint names the variable. A missing permission has its name. |

### Low findings and Notes

| Finding | State | Evidence |
| --- | --- | --- |
| S3 | **Closed** | Run, on the local runtime without `wrangler dev`: 401 and 429 come before the body over REST, MCP and A2A. A caller that may go on waits for its body. |
| S4 | **Closed** | Run: the small blocks run in the e2e part `steps`, and the tests compare each block. |
| S5, S6, S7, S10 | **Closed** | Read: each text is there and agrees with the code. |
| S8 | **Closed** | Read: the case is in the test, and it passes. |
| S9 | **Closed** | Run: the test, and a mutation. |
| S11 | **Closed** | Run: without the closed default, a test of `worker-host` fails. |
| N1, N3 | No change, as the review says | — |
| N2 | **Closed** | Reasoning. I did not run the e2e part `limits`. |
| N4 | **Closed** | Run: a 400 has no challenge, and a mutation is found. |
| C6 | **Closed** | Run: in a terminal, `login --with-token` uses the hidden question. |
| C7 | **Closed** for the place of the review | Run: control, joiner, selector and tag characters inside a token. Another way is R1. A rest is R7. |
| C8 | **Closed** for the place of the review | Run. The new hint of C9 has a similar case: R2. |
| C9 | **Closed** | Run: the whole command, with quotes, `$( )` and backticks as one shell word. |
| C10 | **Closed** | Run: cursors, JSON text, `1e999` and 200 lists in each other. A number field is R3. |
| C11 | **Closed** | Run, debug build: 4,000 fields in 0.04 s, 40,000 in 0.44 s. |
| C12 | **Closed** | Run: the tests and two mutations. I compared the list of characters with the one that I know of Unicode, not with the file. |
| C13 | **Closed** | Run: each command of the neutral registry has its form, effects, token and output. See R8. |
| C14 | **Closed** | Run: five of the ten guards undone again, and a test failed for each. |
| C16, C17, C18 | **Closed** | Run: the tests, `unknown` in `doctor` without a token route, and `--title=-5`. |
| C19 | Open by decision | It can come later without a break. |
| "Simpler" | **Closed** | Read: one permission step, one function that cleans and masks, and the three private names. |

## New findings

### R1 — Low — `doctor` can show the whole token

Place: `crates/cli-base/src/session.rs` (`send`), `src/error.rs` (`safe`) and `src/builtin/doctor.rs`.

The name of a missing permission comes from a header of the server. `CliError::safe` masks the code, the
message and the hint, but not this name. The hint is made from it later. `Output::error` masks again, but
`doctor` prints the hint as data, and there is no second mask.

Proof (run): a 403 whose header repeats the token as the name of the permission. `files doctor` and
`files doctor --json` show the whole token on the standard output. `status`, a normal command and `--debug`
show only its start. The existing test for this name looks at a normal command only.

Effect: the server already has the token, so it gains nothing. But the output of `doctor` is what people
put in a report or a log. The README says that a token is shown only as its start, also when a server sends
it back. This is new: it came with the correction of C5.

Correction: mask `permission` in `CliError::safe` too. I tried this one line: the output is masked, and all tests
of the crate pass. Add `files doctor` and `files doctor --json` to the test
`the_name_of_a_permission_is_text_of_a_server`.

### R2 — Low — the corrected command can repeat a password in an address without `https://`

Place: `crates/cli-base/src/usage.rs` (`shown`).

Proof (run): `--server me:PASSWORD@files.example`, and a typing error in the command. The hint repeats the
address. With `https://` in front it does not. The error of the address itself hides everything with an
`@`, in both forms.

Effect: a person who forgets `https://` has the password one more time in the terminal or in a log.

Correction: for the value of `--server`, use the rule of `server.rs`: no address with an `@`. Do not use
it for every argument, because an email address is a good value.

### R3 — Low — a number field can still change, and the README says "never"

Place: `crates/agent-cli/src/value.rs` (`read`, `Kind::Number`) and the README, "A value never changes on the
way".

Proof (run), a tool with a field of the type `f64`:

```text
--w 9007199254740993          -> {"w":9007199254740992.0}
--w 12345678901234567890123   -> {"w":1.2345678901234568e+22}
```

The same text in a JSON field is an error now. C10 was about JSON text, so C10 is closed.

Effect: small. A tool with such a field keeps no more digits itself. But the sentence is not true.

Correction: use `is_kept` of `scan.rs` in `number`, or say in the README that the sentence is about JSON text
and cursors.

### R4 — Low — after `--`, the hint is a command that does not run

Place: `crates/cli-base/src/usage.rs` (`explain`, the change with `=`).

Proof (run): `files pack -- --cod` gives "Use = before this value: files pack --=--cod". This line is an error
too. `--` is taken as a flag, and the parser then has a different error, so the change looks better.

Effect: a rare command line, and a hint that does not help. Nothing wrong runs.

Correction: a flag here has more than two characters. I tried it: the hint goes away, and the tests
pass.

### Notes

- **R5 — `Caller::answer` trusts `Allowed` without a token.** Run: a `Caller` with `Admission::Allowed` and
  `token: None` runs every tool, also one with no permission in the list. `caller::caller` never makes such a
  value. But both fields are public, and a handler that takes the token out (`caller.token.take()`) before
  `answer` makes it. Closed is safer: give `Forbidden` for a token tool in this case, with a test.
- **R6 — a 303 after a change.** Run: the hint is "Check the address of the server". A 303 after a `POST` can mean
  that the change was made. `agent-surface` never sends one. Add 303 to `can_be_done`, or leave it.
- **R7 — a token with a space or a line break in it.** Run: a server that sends the token in pieces, with a
  space, a tab or a line break between them, still gets these pieces into an error. No mask can find every form. One
  sentence in "Risks you accept" of `cli-base` is enough.
- **R8 — `login` says `changes`, and it overwrites.** Run: a second `login` replaces the saved token. The comment
  of `Entry::changes` says "removes or overwrites nothing". Use `removes`, or say in the comment that it is about
  the data of the server.
- **R9 — two guards with no test.** See below.

## Guards

Run: 34 guards undone one at a time, each in a copy. A test failed for 32, and none was a compile error. All tests
pass with these two changes:

| Place | Change | Effect today |
| --- | --- | --- |
| `cli-base`, `answer.rs`, `data` | The missing permission is kept for every status, not only for a 403 | A 401 with this challenge would be "no permission" and not "refused" |
| `agent-cli`, `prepared.rs`, `run` | The check of the token comes before every dangerous tool, also a public one | A public dangerous tool would need a token |

## Texts and update

- **From 0.6.0** (run): the tests and the SQLite example of `v0.6.0` against the crates of now. Every compile error is
  one of the two that step 2 of the changelog of `api-tokens` names: the permissions in `sql::create`, and two
  fields of `FoundRow`. The new variant `Interface::Cli` is in the changelog of `agent-surface` as a break. So a user
  can update with the text that is there.
- The READMEs, the changelogs and the guide agree with the code, except for the sentences of R1 and R3. I did not
  count the 109 checks of the e2e script.

## Is each file part of the corrections?

Yes. The pages under `docs/ikarita/` come from the map tool for the changed parts. The new files of `cli-base`
(`answer.rs`, `credentials.rs`, `shell.rs`, `builtin/form.rs`) and of `agent-cli` (`scan.rs`, `value.rs`) split
files that would be too long, and each has one subject.

I found nothing that must be simpler. `scan.rs` reads JSON text a second time, after the parser. This is the price of
no `preserve_order` for the whole workspace, and the text is always valid JSON there.

## What I tried that held

- **A refused caller without a body** (run): 401, 403 and 429 over MCP and A2A, and the slow body over all three. An
  empty body of a good caller is still a parse error.
- **`client_request`** (run): `5.0` and `-1` for a whole number, an input that is a list, an empty text, and digits that
  are too many for an id.
- **The next page** (run): a cursor with `$( )` and backticks is one word. A cursor that changed, or with an invisible
  character, gives a note and no command.
- **Other texts with the token** (run): the description of a token, its keys, `status --json` and `--debug`.
- **The hint of a dangerous command** (run): it is a text, and nothing runs. `--yes` is there only when the person typed
  it.

## What I did not check

- A deployed Worker, and what Cloudflare does with the rest of a body that nobody read.
- The e2e parts `callers`, `activity`, `bodies`, `database`, `mail`, `limits`, `broken` and `no_bindings`. The lead
  session ran them.
- Clippy, `cargo deny`, `cargo audit` and the wasm32 builds. The lead session ran them.
- The real keychain, fish, PowerShell, Windows, Linux, and a real HTTPS server or proxy.
- The official MCP and A2A client programs.
- The numbers 16 and 64 of the authors' own mutations.
- An independent check of this recheck. No other agent has read it.
