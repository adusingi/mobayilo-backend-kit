---
type: Review
title: "Fixes of review 31 (0.7.0)"
description: What was corrected for each finding of review 31 and of its recheck before 0.7.0 — the server side and the command line side — with the commit, the test that fails without the correction, and what stays open.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:09+09:00" }
---

# Fixes of review 31

## Server side

The findings are in [review 31, server side](31-server.md). The CTO session decided each correction.
S2 is in the table of the command line side. Every other finding was checked
in the code first, and each one was right. Each correction of code was undone one time, alone, in a
copy of the repository: a test failed for 16 of 16, and none was a compile error.

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| S1 — 0.6.0 gives a limited token everything | One step in the README ("Update a database of 0.6.0") and in the CHANGELOG of `api-tokens`: what the old program does, no limited token before the old version has no more traffic, and revoke the limited tokens before a return. | `7b26716` | — (text) |
| S3 — a refused caller costs its body | `surface::request` takes the `Admission` and reads the body only for `Anonymous` and `Allowed`. `/mcp` and `/a2a` of `agent-surface` now answer the 401 or 403 also for an empty body; before, that was a parse error. MCP leaves out the id, A2A gives `null`. | `c0d4868`, `a5e68d5` | `a_refused_caller_hears_why_also_without_a_body` in `mcp_access` and `a2a_access`; e2e part `slow` |
| S4 — README lines that do not compile | The small blocks of `worker-host` and `agent-activity` are whole functions, marked in `examples/agent-worker`. The e2e part `steps` also runs them. A test counts the blocks, so that a new one cannot stay without a comparison. | `a5e68d5` | `the_readme_of_worker_host_shows_this_worker`, `the_readme_of_agent_activity_shows_this_code`, `every_block_of_rust_in_the_two_readmes_is_compared` |
| S5 — the interface is what the client says | "Risks you accept" of `agent-activity`, point 8. | `a5e68d5` | — (text) |
| S6 — a large call makes a record over REST only | "Risks you accept" of `agent-activity`, point 9. | `a5e68d5` | — (text) |
| S7 — the batch loses refused and failed calls | README of `agent-activity`: with the batch, call `keep` when the outcome is not `ok`. Not in the example: no tool of it uses the batch, and a change of a tool for this is not small. | `a5e68d5` | — (text) |
| S8 — no test for a first part of exactly the limit | The missing case. The code was correct. | `f93b194` | `a_larger_body_stops_after_the_chunk_that_passes_the_limit` |
| S9 — an origin with the default port | `Origin::new` refuses `:443` with `https`, `:80` with `http`, the port 0, and a zero in front of a port. `Error::OriginPort` says what is wrong. Hosts like `https://..` are still accepted: the finding asks only for the ports. | `a5e68d5` | `a_port_that_no_browser_sends_is_refused_with_its_own_error` |
| S10 — a name can be cut | The sentence in the README and the comment of `MAX_NAME_BYTES`. | `a5e68d5` | — (text) |
| S11 and "Simpler" — copies of the permission step | `Caller::answer` of `worker-host` does the step for REST, MCP and A2A; the product gives only `permission_of`. `examples/agent-worker` uses it and has no copy. The README of `api-tokens` sends a Worker there and keeps its block for other hosts. The README of `agent-surface` points to `admit_request` of `rate-limit` and keeps only the step from there to `Admission`; a test compares both texts. | `a5e68d5`, `7b26716` | `a_tool_with_no_answer_is_closed_for_every_token`, `a_token_runs_a_tool_only_with_its_permission`, `a_public_tool_needs_no_permission_and_no_token`; for the open default that the reviewer tried, `a_tool_that_nobody_named_has_no_permission` |
| N1 — `ORDER BY at` has no test | No change. The review says to keep the clause, and the index gives the same order, so no test can see it. | — | — |
| N2 — a 503 in the place of a 429 | `Bindings::failed` is only for a count that failed at a level that refuses then. | `a5e68d5` | e2e part `limits`: "a failed count is remembered only where it refuses" |
| N3 — `chrono` is unmaintained | No change, as the review says: it is no vulnerability and comes with `worker`. | — | — |
| N4 — a 400 that names a missing permission | The challenge is only on the 403, in `Caller::answer` and in the block of `api-tokens`. | `a5e68d5`, `7b26716` | `only_the_403_says_which_permission_is_missing` in `worker-host` and in `readme_host` |

### The proof of S3

`wrangler dev` cannot show this correction. It reads the whole body before it gives the answer of the
Worker, also for a route that reads nothing. So the slow body in the review was held by two things: the
Worker, as the review says, and `wrangler dev`. The e2e part `slow` runs the same build on the same
local runtime without `wrangler dev` (`scripts/bare.mjs`). A request promises 60,000 bytes, sends 100
and waits:

| Caller | Before | After |
| --- | --- | --- |
| Refused token, over REST, MCP and A2A | No answer in 4 seconds | 401 at once |
| Over the limit, over REST, MCP and A2A | No answer in 4 seconds | 429 at once |
| No token, within the limit (the control) | No answer in 4 seconds | No answer in 4 seconds: its body is read |

### What stays open on the server side

- How the edge of Cloudflare handles the rest of a body that the Worker did not read. Nothing ran on a
  deployed Worker.
- `/mcp` and `/a2a` give a refused caller no message id when the host is `worker-host`. The official MCP
  and A2A client programs did not run against this.
- No other agent has reviewed these corrections.

## Command line side

The findings are in [review 31, command line side](31-command-line.md), and S2 is in the server side. The
CTO session decided each correction. Every finding was checked in the code first, and each one was right.
Each correction of code was undone one time, alone, in a copy of the repository: a test failed for 64
of 64, and none was a compile error. In the first run one of them had no test (`removes` for a dangerous
tool); it has one now. A second mask in the hint of a typing error did nothing and was removed.

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| C1 — emoji stop a list | The cut counts the selector that makes a character wider, and the spaces can no longer go below zero. | `a88b2b5` | `a_cut_text_is_never_wider_than_its_column`, `a_title_with_emoji_does_not_stop_a_list` |
| C2 — a change is sent again | `answer_lost` (exit 7) when the request went out and no good answer came back. The hint says that the change may have happened, and to look first. "Try again" is only for a request that was not sent and for a call that is `repeatable`; `agent-cli` sets it from `read_only` and `idempotent`. A 408, a 5xx, a page that is no answer of the API and an answer that is too large keep their code and get the same hint. | `77a238f` | the tests of `cli-base/tests/lost.rs`, `only_a_change_that_can_repeat_gets_try_again` |
| C3 — one long text fills each row | Without a terminal a column is not filled above 40 columns. The text is not cut. | `a88b2b5` | `a_long_cell_does_not_make_the_other_rows_long` |
| C4 — a command for a part of a tool | No command, and `testkit::check` names the tool and the reason: a choice between forms, fields with any name, or a field that no flag gives. Two more cases of the same kind: a required field that can be `null` has a `--clear-` flag, and a list with `null` in it is JSON text. | `2d0fe97` | `a_tool_that_a_command_cannot_call_completely_has_no_command`, `a_required_field_that_can_be_null_can_get_null` |
| C5 — the wrong repair | The hint names the variable when the token comes from there, else `login`. For `insufficient_scope` it shows the name of the permission, as clean and short text, and does not say that the token is bad. `status` says "no permission" and not "refused". | `77a238f` | the tests of `cli-base/tests/repair.rs` |
| C6 — `login --with-token` waits in silence | In a terminal it asks the hidden question. | `f421c00` | `login_never_waits_for_a_token_that_the_terminal_shows` |
| C7 — a token passes the mask | One function, `token::safe`, cleans first and then masks. The client, the output, `--debug` and the description of a token use it. With `--json` the text of an error is the clean text. | `a88b2b5` | `a_token_with_invisible_characters_in_it_is_hidden` |
| C8 — a password is shown | An address with an `@` is not repeated. | `a88b2b5` | `a_password_in_the_address_of_the_server_is_not_repeated` |
| C9 — "Did you mean" does not run | The whole command with one word corrected, each value as one shell word. The parser must agree with the correction, so the same word as the value of another flag stays. A token is masked. With a password, or a value that a shell line cannot hold, the short form stays. | `e42232b` | `the_hint_is_the_whole_command`, `a_secret_in_the_command_is_not_repeated` |
| C10 — a number changes | A cursor must be a text or a whole number that was kept. JSON text with a number that would change, or with one name two times in an object, is an error. A view that fails is `unreadable_answer` (exit 1), and says that the call is done. | `2d0fe97` | `a_cursor_is_never_changed_and_never_very_long`, `json_text_arrives_as_it_was_written`, `a_view_that_fails_does_not_say_that_the_call_failed` |
| C11 — the time grows with the square | The order of the keys is read one time. `names::place` is gone. | `2d0fe97` | `the_time_does_not_grow_with_the_square_of_the_fields` |
| C12 — length and invisible characters | Every character that Unicode calls "default ignorable" is removed, except U+200D and U+FE0F; in JSON data they are `\uXXXX`. Code and message of an error, and each field in a note: 500 characters. A value for the next page: 4,096 bytes. All is in the guide (A7, A10). | `a88b2b5`, `2d0fe97` | `every_character_that_a_person_cannot_see_is_removed`, `a_long_message_of_the_server_is_cut`, `a_note_does_not_repeat_a_long_text`, `a_cursor_is_never_changed_and_never_very_long` |
| C13 — `commands --json` leaves things out | For each command: `changes`, `removes`, `needs_token`, `form` and `output` (a JSON Schema). For each argument: `form`, the type `json`, and `instead`. `testkit::check` wants them from every command. | `e68c429` | `commands_describes_the_whole_program`, `a_default_is_shown_and_not_sent`, `a_command_says_what_an_agent_must_know`, `the_description_says_what_a_tool_does_to_the_data` |
| C14 — ten guards without a test | `Fake` sets each of the three terminals alone. Each of the ten guards has a test, and the shell test also runs zsh. | `f421c00`, `e42232b`, `2d0fe97` | `cli-base/tests/terminal.rs`, `a_host_in_no_proxy_is_called_directly`, `the_limits_of_a_call`, `a_shell_reads_the_same_text_back`, `a_cursor_is_never_changed_and_never_very_long`, `a_question_comes_after_the_check_of_the_token` |
| S2 and C15 — another record | `client_request` refuses `id` and `slug` together, a path or query value that the router would read as another one, and a field that a tool without a body does not have. In `agent-cli`, digits are the number `id` and all else is `slug`. `007` is an error that names the record 7. | `d92e14e` | `an_input_that_the_router_reads_as_another_one_is_refused`, `digits_are_an_id_and_all_else_is_a_slug` |
| C16 — the question comes first | `Session::require_token` before the question. | `e68c429` | `a_question_comes_after_the_check_of_the_token` |
| C17 — `doctor` says "ok" | "unknown", and `null` with `--json`, for a token that nobody checked and for the whole. The exit code stays 0. | `f421c00` | `doctor_does_not_say_ok_for_a_token_that_nobody_checked` |
| C18 — a value with a dash | The hint is the command with `=`. It also helps for `--on false`. | `e42232b` | `a_value_that_needs_an_equals_sign_gets_it` |
| C19 — no second name for a command | No change. It waits until a product needs it. It can come later without a break, because it only adds a name. | — | — |
| "Simpler" | `TokenStore`, `CliError::from_status` and `plain::lines` are private. The other two points are C7 and C11. | `a88b2b5` | — (the compiler) |

The documents (guide, READMEs, changelogs) are in `ee55a46`.

### What the corrections cost

- Invisible characters also have a good use. The flag of a region becomes a black flag, and U+200C of Persian
  and the variants of some Japanese letters go away in the text for people. The JSON data keeps them.
- With `client_request`, a program that gives the id as a text (`{"id":"7"}`) now gets an error.
- A command by hand must say more: `repeatable` for its call, and what it changes, needs and prints.

### What stays open on the command line side

- C19, until a product needs it.
- A tool whose input is one of several forms has no command. A flag for the whole input as JSON can come later.
- The real keychain, fish, PowerShell, Windows, Linux and a real HTTPS server were not run.
- After a lost answer the hint names the list of all commands, not the one command that shows the record.
- No other agent has reviewed these corrections.

## After the recheck

The findings are in [recheck 31](31-recheck.md). The CTO session corrected them. Each test was written
first and failed, except the two of R9: those guards were correct, and each of the two tests failed when
its guard was undone.

| Finding | Correction | Test that fails without it |
| --- | --- | --- |
| R1 — `doctor` can show the whole token | `CliError::safe` masks the name of the permission too | `the_name_of_a_permission_is_text_of_a_server` |
| R2 — a password in an address without `https://` | The value of `--server` is not repeated when it has an `@` | `a_secret_in_the_command_is_not_repeated` |
| R3 — a number field can change | A number that would be sent as another number is an error | `a_wrong_value_sends_nothing` |
| R4 — a hint that does not run after `--` | `--` alone is no flag | `a_value_that_needs_an_equals_sign_gets_it` |
| R5 — `Allowed` with no token | `Caller::answer` refuses every tool that is not public | `without_its_token_an_allowed_caller_runs_no_tool` |
| R6 — a 303 after a change | It counts as an answer that can mean "done" | `a_server_that_fails_can_have_made_the_change` |
| R7 — a token in pieces | "Risks you accept" of `cli-base`, point 9 | — (text) |
| R8 — `login` overwrites | `login` says `removes` | `commands_describes_the_whole_program` |
| R9 — two guards with no test | Two tests: a 401 is never "no permission", and a public tool that removes data needs no token | `a_missing_permission_has_its_name`, `a_question_comes_after_the_check_of_the_token` |

No other agent has read these last corrections.
