---
type: Review
title: "Review 31, command line side: cli-base, agent-cli and the client request"
description: Independent review of tickets 26 and 27 before 0.7.0 — the token, text of a server in a terminal, commands from a registry, exit codes, shells and completion — with runs of the example programs, 28 guard mutations, each rule of the command line guide, and the answer if each file is part of its ticket.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T18:29:32+09:00" }
---

# Review 31, command line side: cli-base, agent-cli and the client request

Commit `2f13a80` of `feat/cli-crates`, compared with `04f4d7e`. Scope:

- [ticket 26](../tickets/26-cli-base.md): `crates/cli-base`
- [ticket 27](../tickets/27-agent-cli.md): `crates/agent-cli`, and in `crates/agent-surface`
  `rest::client_request` and `Interface::Cli`
- the [command line guide](../cli-guide.md), which both must follow

The server side has [its own review](31-server.md). Its findings are not repeated here; C15 is about
the correction of its S2. I wrote none of this code.

Method: I read the tickets, the guide, the diff and the files. Then I worked in a copy outside the
repository: throwaway tests with the fake computer and a local server, the two example programs in a
pipe and in a pseudo-terminal, the shells of this computer, and changed guards. "Run" means that a
command gave the result. "Reasoning" means that I followed the code and did not run it. The keychain of
the computer was not used.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --all-features` for `cli-base`, `agent-cli`, `agent-surface` | Pass |
| `cargo clippy --all-targets --all-features -- -D warnings` for the three | Pass |
| `cargo fmt --check`, `cargo deny --offline check` | Pass |
| Files under 300 lines | Pass, the longest source file has 278 |

## Verdict

**Release after the five Medium findings are corrected.** I found no way to make the program send its
token to a wrong server. Nothing that a server sends became a flag or a second command in the shells
that I ran. The Medium findings are a crash on a normal title, a hint that can make a change happen two
times, very large output for an agent, a tool that the command line cannot call although the check says
that all is good, and a wrong repair for a refused token.

The same verdict for each crate, in the form that the website reads. The CTO session added this table from
the text above; the reviewer gave one verdict for the whole scope.

| Crate | Verdict | Medium findings |
| --- | --- | --- |
| `cli-base` | **Release after fixes** | C1, C2, C3, C5 |
| `agent-cli` | **Release after fixes** | C4 |
| `agent-surface` | **Release after fixes** | S2 of the server side, with C15 |

| Severity | Number |
| --- | --- |
| Critical | 0 |
| High | 0 |
| Medium | 5 |
| Low | 9 |
| Note | 5 |

## Medium

### C1 — a title with some emoji stops the program

Place: `crates/cli-base/src/table.rs:82` (`cut`) and `:45` (`Table::render`).

`cut` adds the widths of single characters. `render` measures the whole text. The two differ for a
character that a variation selector makes an emoji: one column alone, two columns together. So the cut
text can be wider than its column, and `width + GAP - cell.width()` goes below zero.

Proof (run): one file with a title of 20 red hearts, in a terminal of 40 columns. A debug build panics
with "attempt to subtract with overflow", a release build with "capacity overflow". In a terminal of 200
columns the same list is correct.

Effect: one title of another person stops every list that holds it, in a terminal where the column must
be cut. The exit code is 101, which is not in the list of codes. The text on the terminal is a Rust panic
and not an error with a hint. A pipe and `--json` are not affected.

Correction: measure the cut text in the same way as the whole text: stop when `out.width()` reaches the
column. I tried this, and the list is correct. Use `saturating_sub` in `render` too, and add this title to
the tests.

### C2 — after a lost answer, the hint says to send the change again

Place: `crates/cli-base/src/client.rs:195` (`unreachable`) and `:226`, for every method.

Proof (run): a server reads the whole `POST` of `write-note` and closes the connection without an answer.
The program says "Cannot reach … try again", exit code 7. The same hint comes when the answer stops in
the middle or takes too long. For a 500 it is "Try again later".

Effect: the server had the request, so the change may be done. A person, and even more an agent, follows
the hint and makes a second note. This is against rule A4 of the guide ("not two things"). The registry
knows if a repeat is safe (`Effects::idempotent`), but `agent-cli` does not use it.

Correction: separate "no connection" (nothing was sent) from a failure after the request went out. In the
second case, for a method that is not `GET`, say "The change may be done. Check it before you run the
command again", with a code of its own, for example `answer_lost`. Then a later version can read
`idempotent`. The full disk hint in `output.rs` already uses such a text.

### C3 — one long text makes each row of a table as long, also in a pipe

Place: `crates/cli-base/src/table.rs:45` and `:54` (`widths`).

Without a terminal no column has a limit, and each row is filled with spaces up to the widest cell.

Proof (run), with a link after the title:

| Records | Longest title | Answer of the server | Output of the program |
| --- | --- | --- | --- |
| 20 | 5,000 characters | 6 KB | 106 KB |
| 200 | 20,000 characters | 32 KB | 4 MB |

Effect: `agent-cli` shows every field that is not an object, so a description or a body is a column by
default. An agent that reads the table without `--json` pays for the spaces (rule A6). The size is the
number of records times the longest cell, so an answer below the limit of 32 MiB can need more memory
than the computer has (reasoning).

Correction: without a terminal, do not fill more than a fixed width, for example 40 columns. A longer cell
then only moves the rest of its own line. Each record is still one complete line.

### C4 — a tool with a choice in its input has no flags for it, and the check says that all is good

Place: `crates/agent-cli/src/field.rs:83` (only `properties` of the root), and `src/testkit.rs`.

A Rust input with `#[serde(flatten)]` on an enum gives an object schema with `properties` and a `oneOf`.
The fields of the enum are only in the `oneOf`.

Proof (run): a tool with `name` and a target that is an address or a link, with the example
`{"name":"x","kind":"email","address":"a@example.com"}`. `agent_surface::testkit::check` and
`agent_cli::testkit::check` both pass. The command has only `--name`. Its example in the help is
`export-note --name x`, which leaves out two required fields. `--kind` is an unknown argument.

Effect: the command exists, its help looks complete, and no command line can make a good call. The README
promises that each input field is a flag and that the help has an example that works. The comment "makes
no wrong request" is not true here.

Correction: a mistake in `mistakes::find` when a field of the tool example is no field of the command, and
when the root of the input schema has `oneOf`, `anyOf`, `allOf` or a required field that is not in
`properties`. Then the command is absent and the check names it. A flag `--input <json>` for such a tool
can come later.

### C5 — the repair for a refused token is often the wrong one

Place: `crates/cli-base/src/session.rs:140` and `:207` (`new_token_hint`), `src/client.rs:219`.

Every 401 and 403 gets "Make a token at …, then run: files login".

Proof (run):

- The token comes from the variable, and the server says 401. The hint names `login`. But the variable is
  used before the keychain, so after `login` the next call sends the old token again. On a machine with no
  keychain, `login` cannot save at all.
- The server says 403 with `insufficient_scope` and the missing permission in `WWW-Authenticate`, as the
  README of `api-tokens` in this release does. The program does not read this header. The person sees
  "This token may not call this tool", and the advice to make a token, but not which permission it needs.

Effect: a person or an agent follows the hint, and gets the same error. Permissions are new in 0.7.0, so
this will be a usual error.

Correction: when the source is the variable, say "Put a new token in FILES_TOKEN". For a 403 with
`insufficient_scope`, show the name of the permission (as plain text), and say that the token needs it. A
test for each.

## Low

### C6 — `login --with-token` in a terminal waits in silence and shows the token

Place: `crates/cli-base/src/builtin/login.rs:53`. There is no check if the standard input is a terminal.

Proof (run, pseudo-terminal): the program prints nothing and waits, and the terminal shows each letter that
is typed. Against rule 13 ("never waits in silence") and the reason for the hidden question.

Correction: in a terminal, ask the hidden question also with `--with-token`, or refuse and name `login`.

### C7 — a control character inside a token passes the mask

Place: `crates/cli-base/src/output.rs:137` and `:147`, `src/session.rs:138`, `src/builtin/probe.rs`. The
mask comes first, and `plain::line` removes the control characters after it.

Proof (run): a 401 whose message has the token with a control character after each few letters. The error on
standard error shows the whole token, in one piece. `debug` has the other order and is correct.

Effect: the server already has this token, so it gains nothing. But the log of a CI or of an agent now has
it, and the README says that no output shows a token.

Correction: clean first, then mask, in all places, as `debug` does. With `--json` the characters stay as
`\uXXXX`; there, mask over the cleaned text or refuse the message.

### C8 — a password in the address of the server is shown

Place: `crates/cli-base/src/server.rs:56`. The address with a name and a password is refused, and the error
repeats it. Proof (run): the error shows the password that was in `FILES_SERVER`. `CONTRIBUTING.md` says
that no secret is in an error.

Correction: do not repeat the address when it has a name or a password.

### C9 — "Did you mean" is not the command to run

Place: `crates/cli-base/src/usage.rs:45`, `:48` and `:91`.

Proof (run):

```text
files rename 1 --titel x --dry-run   -> Did you mean: files rename --title
opt-note --mode fast                 -> Did you mean: Fast
files --server login lst             -> Did you mean: files login list
```

The first two leave out the values of the person, so the line does not run. The example in section 5 of the
guide shows the whole command, and rule A2 says "the exact next command". In the third, a value is read as a
word of the command. A test fixes the first form, so it is a choice, but not the one of the guide.

Correction: take the arguments of the person and replace only the wrong word, each one as a shell word and
masked. Skip the value of `--server` in `words`.

### C10 — a number that is too large, or deep JSON, gives a wrong result

Places: `crates/cli-base/src/output.rs:99`; `crates/agent-cli/src/field.rs:117` and `:229`.

Proof (run):

- `"next_cursor":18446744073709551616` gives `Next page: … --cursor 1.8446744073709552e+19`. This is another
  cursor, in a line that the README calls exact.
- `--any 12345678901234567890123`, for a field that takes JSON text, sends `1.2345678901234568e+22`.
- `1e999`, or 200 lists in each other, is good with `--json` (exit 0). Without it the program says "cannot be
  read", exit 7. After a change, the change is done and the program reports a failure of the network
  (reasoning: `run` prints after the call).

Correction: accept a number as a cursor only when it is a whole number. Refuse a JSON text that is not
the same after it was read. When the call was good and only the view fails, say that the call is done.

### C11 — the time for a view grows with the square of the number of fields

Place: `crates/agent-cli/src/names.rs:25` (`place`), used as a sort key in `src/view.rs:81` and `:98`, and
`columns.contains` in `:77`. Each comparison searches the whole answer from its start.

Proof (run), one object, `agent-cli` in a release build:

| Fields | Answer | Time |
| --- | --- | --- |
| 1,000 | 72 KB | 0.16 s |
| 2,000 | 145 KB | 0.67 s |
| 4,000 | 291 KB | 2.8 s |

Effect: the time limit of the call does not count here. An answer of some megabytes with many fields, for
example a list of translations, does not end in a useful time. `--json` is quick.

Correction: read the order of the keys one time, or use `sort_by_cached_key` and a set for the columns as a
first step. The `preserve_order` feature of `serde_json` makes `place` unnecessary, but it changes the whole
workspace.

### C12 — a text has no limit of length, and invisible characters stay

Places: `crates/cli-base/src/output.rs` (`error`, `note`), `crates/cli-base/src/plain.rs:92`.

Proof (run): an error message of 1 MB is printed whole, and a cursor of 1 MB is printed in the command for the
next page. U+200B, U+2060, U+FEFF, U+00AD and the tag characters from U+E0000 pass to the output unchanged.

Effect: an agent reads all of it. Tag characters are not visible for the person, but an agent can read them as
text, so the two do not see the same title. Rule A7 names only control characters, so this is a gap of the
guide too.

Correction: cut a message of a server, for example at 500 characters, and give no command for a cursor above
some kilobytes. Remove the tag characters and the other invisible ones above, but keep U+200D and U+FE0F, which
emoji and some languages need. Use `\uXXXX` in `--json`, as for the others.

### C13 — `commands --json` leaves out what an agent must know

Place: `crates/cli-base/src/builtin/commands.rs:101` and `:111`.

Proof (run), compared with what the program does:

- A yes/no field has the type `boolean`. `--on false` is an error, only `--on=false` works. Nothing in the JSON
  says it, and the hint is only "See: … --help".
- A field for JSON text has the type `string`. The help shows `<json>`.
- A required list says `"required": true`, also when `--clear-tags` is given in its place.
- Nothing says that a command changes data, removes data or needs a token. An agent must find the flags
  `--dry-run` and `--yes`, or a sentence in `details`.

Correction: a field such as `"form": "--on[=true|false]"`, the type `json`, and `changes`, `destructive` and
`needs_token` for a command. Do it before the release: the JSON is a promise (rule 41).

### C14 — ten guards have no test that fails without them

Proof (run): 28 guards changed one at a time. 18 made a test fail. All tests pass with these changes:

| Place | Change |
| --- | --- |
| `session.rs`, `can_ask` | The standard input need not be a terminal |
| `session.rs`, `can_ask` | The standard error need not be a terminal |
| `output.rs`, `print` | The width of the standard error for a table |
| `output.rs`, `error` | The colour of an error follows the standard output |
| `client.rs`, `proxy` | `NO_PROXY` is not used |
| `machine.rs`, `Limits::DEFAULT` | 900 seconds in the place of 90 |
| `login.rs` | No note that the variable is used before the keychain |
| `agent-cli`, `line.rs`, `is_simple` | `=` needs no quotes. In zsh, a word that starts with `=` is then replaced |
| `agent-cli`, `field.rs`, `accepts` | A number is no cursor for a text field |
| `agent-cli`, `prepared.rs`, `question` | An empty text in the place of "(not given)" |

The first four have one cause: `Fake::terminal` makes the input and both outputs a terminal together. So no
product can test `program | other` with a question either.

Correction: let `Fake` set each of the three alone, and add the cases. Put `=ls` in the list of
`a_shell_reads_the_same_text_back`, and run it also with zsh when the computer has it.

## Note

- **C15 — the "simplest" correction of S2 breaks `agent-cli`.** S2 proposes to build the input again and refuse
  a difference. `agent-cli` gives the value of an `IdOrSlug` field as the text `id`, for example
  `{"id":"saw"}` or `{"id":"1"}`, and the router makes `{"slug":"saw"}` and `{"id":1}`. Run: with this correction
  three tests of `agent-cli` fail, and `get-item --id 1` is refused. Correct `Field` at the same time: digits are
  the number `id`, all else is `slug`. S2 itself is not worse for a command line, because a person types one
  value. But `get-item --id 007` is the record 7, and no command can name a slug of digits.
- **C16 — a question comes before the check of the token.** Run: `delete-note 1` without a token asks, takes the
  yes, and then says "no token". Rule 28 wants all checks first. Nothing is sent.
- **C17 — `doctor` says "ok" for a token that nobody checked.** Run, with `catalog`, which has no `token_route`:
  `ok token: cat_AAAA… not checked`, exit 0. The text is true, the word "ok" and `"ok": true` are not.
- **C18 — a value that starts with a dash needs `=`.** Run: `--title -5` is "Unexpected argument '-5' found" with
  the hint "See: … --help". `--title=-5` works. The hint could say so.
- **C19 — no command can have a second name.** When `list-items` becomes `items list`, the old words stop at once.
  Rule 40 wants a warning first, and rule 4 allows a fixed alias.

## The rules of the guide

Rules that are kept have no line here. "Host" means that the product must do it, and the README says so or
should.

| Rule | State | Example |
| --- | --- | --- |
| 2, and "the main thing has no noun" | By default not | `list_items` is `list-items`. The example `catalog` has `items list` beside `rename-item` and `save-item` |
| 5 | By default not | `rename-item --id 1`, `search-items --q saw`. `positional` corrects it. Host |
| 11 | Partly | A group (`catalog items --help`) has no example |
| 13 | Not kept | C6 |
| 17 | Partly | The generic table leaves out fields that are objects, with no note. The README says it |
| 19, A5 | Partly | After a change, `agent-cli` shows the record, and has no place for the next command except a `view` |
| 26 | Partly | "connection closed before message completed", "os error 27" without `--debug` |
| 27, A3 | Not kept for a panic | Exit 101 (C1) |
| 28 | Partly | C16 |
| 31 | Open, and ticket 26 says it | No question that wants the name of the thing |
| 36, A4 | Not kept | C2 |
| 40 | Not kept | C19 |
| A1 | Partly | C13 |
| A2 | Partly | C5, C9 |
| A6 | Partly | C3, C12. The total is there only when the server sends one; the limit is the one of the server |
| A7 | Kept as written | C12 is about characters that the rule does not name |

Rules 9, 23 and 37 (the project and user files) have no subject in these crates today.

### As a new user

- **A person:** the name alone, `--help` of a command, `status` and the tables are clear. At 80 columns all is
  good. At 40 columns the long help has broken lines in the parts "Token" and "Exit codes", because the program
  puts its own line ends there; the lists and the tables are good. At 20 columns a column has 8 characters, and the
  record can still be recognised.
- **Not clear:** the mix of `items list` and `rename-item` in the example. Why `--q` and not a plain word. That
  `Shown: 5, limit: 10` does not say if there is more.
- **An agent:** the examples, the types, the exit codes and the errors with `--json` are enough to call every tool of
  the neutral registry the first time. It fails at yes/no fields and cannot know which command is dangerous (C13).

## Is each file part of its ticket?

Yes for every file under `crates/cli-base` and `crates/agent-cli`, the four changed source files of `agent-surface` and
their tests, `Cargo.toml`, `CONTRIBUTING.md`, the READMEs, `PROVENANCE.md` and the guide.

Not part of ticket 26 or 27:

- `.github/workflows/ikarita.yml`, `AGENTS.md`, `docs/ikarita/.gitignore`, `docs/ikarita/js-app/`: a new version of
  the map tool. The server side review says the same.
- `docs/rust-crates/tickets/28` to `31` came with the branch of ticket 26. They are the plan of the release, and do no
  harm.

Near the edge, and I would keep it: `views/llms.rs` uses `ClientRequest::target` now. This removes the second copy of
the query code.

### Simpler

- `TokenStore` is public, but every field of `Machine` is private to the crate, and no public function takes a store.
  A product can do nothing with it. Make it private, and remove it from the README.
- `CliError::from_status` and `plain::lines` have no use outside `cli-base`. They can be private until a product needs
  them.
- `names::place` searches text because the parser sorts the fields. With the order read one time (C11), this function
  and its two uses in `view.rs` go away.
- The send path masks an error in `Session::send` and again in `Output::error`. One place is not enough, because
  `doctor` prints an error as data. Keep both, but use one function that cleans and then masks (C7).

## What I tried that held

- **A wrong server** (run), with a token in the variable: another port, `127.0.0.1` against `localhost`, `127.1`, a
  point at the end of the host, a name before the host, a fragment and an empty text. The token went only to the
  default server, also when its name had capitals, wide letters or backslashes. Redirects, a target that starts with
  `@`, and the proxy have tests that fail without the guard.
- **Token output**: help, `status`, `doctor`, `--dry-run`, `--debug`, `Debug`, and a token typed as an argument. Only C6
  and C7 showed one.
- **The next page** (run): `;`, `$( )`, backticks, both quotes, `!!`, `^a^b`, `{a,b}`, `=ls`, `%self`, `~`, `#`, `-`, `--`
  and a wide space, each read back by `sh`, `bash`, `zsh`, `ksh` and `dash`. Every shell gave the same text.
- **`--yes`, `--dry-run`, `--no-input`, `--json`, `--quiet`** in eight mixes: nothing was sent without a yes, and
  `--dry-run` always won over `--yes`.
- **No terminal**: no question waits. A standard input that is closed or empty is not a problem. An answer without a
  line end works.
- **The output**: `| head`, a file that cannot grow (exit 1 and a hint), a closed standard error, and the working line,
  which goes away at 20 columns.
- **Arguments** (run): not UTF-8, empty, `..`, a flag given twice, `NaN`, `1e400`, the largest `u64`, a default that is
  not sent.
- **Completion** (run): the scripts for bash 3.2 and zsh load and complete commands, groups, flags and fixed choices. A
  title with quotes, brackets and `$( )` stays text.
- **Ctrl-C** in the hidden question ends the program (run from bash: code 130), and the terminal shows letters again.
- **A tool named `status`** gets no command, and the check says it.
- **Two programs at the same time**: the crates keep no file. Only the keychain is shared, and the last `login` wins
  (reasoning).

## What I did not check

- The real keychain, and `login` or `logout` of a real program with a good token.
- fish and PowerShell: this computer does not have them. So the promise for fish in the README, and the completion scripts
  for fish, PowerShell and elvish, have no proof here. Windows and Linux were not run either.
- A real HTTPS server, its certificates, a company proxy, and `NO_PROXY` with a real proxy.
- The full 90 seconds, and the memory for an answer near 32 MiB. The size in C3 is a calculation above 4 MB.
- `cargo audit`, because it reads from the network. The review of the server side ran it.
- The numbers of the authors' own changed guards (28 and 40).
- An independent check of this review. No other agent has read it.
