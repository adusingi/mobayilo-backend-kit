---
type: Guide
title: Command line guide
description: The rules that cli-base and agent-cli follow - the best of the PatternFly, clig.dev and Heroku guides, our choice where they disagree, and the rules for agents that they do not have.
tags: [cli, agents, human-first]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T18:50:05+09:00" }
---

# Command line guide

The rules of `cli-base` and `agent-cli`, accepted by the owner on 2027-01-01.

Each rule names its source: **P** is PatternFly, **C** is clig.dev, **H** is Heroku, and **+** is a rule
that none of the three has.

## 1. The idea

**Human first, agent-friendly: one command, one behaviour.** There is no "agent mode", and a program never
tries to guess that an agent runs it. Most of what helps a person also helps an agent: a clear name, an
example, an error that says what to do next.

Only two things change the output:

| What | Who decides | What changes |
| --- | --- | --- |
| Is there a terminal? | The program checks it | Colour, questions, progress, and the cutting of long text |
| `--json` | The caller asks for it | The format of the data and of the errors |

## 2. The rules

### Names

| # | Rule | Source |
| --- | --- | --- |
| 1 | The program name is short, in lowercase, easy to type and not too general. | C |
| 2 | Use the same word for the same action everywhere: `list`, `get`, `update`, `delete`. | P C H |
| 3 | Do not have two commands with almost the same name, such as `update` and `upgrade`. | C |
| 4 | Do not accept a shortened command such as `ins` for `install`. It blocks new names later. A fixed alias is good. | C |

### Arguments and flags

| # | Rule | Source |
| --- | --- | --- |
| 5 | One argument for the thing itself. Everything else is a flag. Many files of the same type are one thing. | P C H |
| 6 | Every flag has a long name. Only the common flags have a short one. | P C |
| 7 | Use the usual names: `--json`, `--quiet`, `--dry-run`, `--yes`, `--no-input`, `--no-color`, `--help`, `--version`. | C H |
| 8 | The default is right for most people. The help shows each default. | P C |
| 9 | `-` means standard input or standard output, where a file is expected. | C |
| 10 | **A secret is never a flag.** Other programs can see it, and the shell keeps it in its history. | C |

### Help

| # | Rule | Source |
| --- | --- | --- |
| 11 | Each command has `--help`, with a description, the usage, the flags and **at least one real example**. | P C H |
| 12 | The common commands and examples come first. | C |
| 13 | The program name alone prints a short help. It never waits in silence. | C |
| 14 | After a typing error, show the whole command with the correct word. Do not run it. | P C |
| 15 | The help links to the web page and says where to report a problem. | P C |

### Output

| # | Rule | Source |
| --- | --- | --- |
| 16 | **Data goes to standard output. All the rest goes to standard error:** progress, warnings, errors, notes. | C H |
| 17 | A table has one record on each line, and each line is complete. `grep` then works. Without a terminal, no column is filled with spaces above 40 characters. | C H |
| 18 | `--json` gives all the fields, also those that the table does not show. | H |
| 19 | After a change, say what changed, and give the next command. Do not stay silent. | P C |
| 20 | Colour is only a help. The word is always there too, such as "error". | P |
| 21 | No colour when there is no terminal, when `NO_COLOR` is set, when `TERM=dumb`, or with `--no-color`. | C H |
| 22 | No animation when there is no terminal. Screen readers need plain text with labels. | P C H |
| 23 | Sort by the most recent or the most useful first. Offer filters. | P |

### Errors

| # | Rule | Source |
| --- | --- | --- |
| 24 | Say **what happened, why, and how to correct it**, in plain words. | P C |
| 25 | Put the most important line last, because the eye is there. | P C |
| 26 | Do not show internal details. They need `--debug`. | P C |
| 27 | Zero is success. Each important type of failure has its own number. | C |
| 28 | Check all the input before the first change. | C |

### Questions and danger

| # | Rule | Source |
| --- | --- | --- |
| 29 | **A question is never the only way.** A flag can always give the answer. | P C H |
| 30 | Ask only in a terminal. Without one, stop at once and name the missing flag. | C |
| 31 | The more danger, the more protection: nothing, then a yes/no question, then typing the name of the thing. | C |
| 32 | Before a large or remote change, `--dry-run` shows what will happen. | P C |
| 33 | Show the default of a question, and let Ctrl-C stop at any time. | P C |

### Strength

| # | Rule | Source |
| --- | --- | --- |
| 34 | Print something in 0.1 seconds, and before each network call that can be slow. | C |
| 35 | Each network call has a time limit. | C |
| 36 | After a failure, the same command can run again and continue. When that is not sure, the error says so (A4). | C |
| 37 | Order of settings: flag, environment, project, user, system. | C |
| 38 | One file to install, and easy to remove. Few dependencies. | C H |
| 39 | Never send usage data without consent. | C |

### Change

| # | Rule | Source |
| --- | --- | --- |
| 40 | Adding is safe. Removing or renaming needs a warning in the program first. | C H |
| 41 | The text for people can improve. **The JSON is a promise.** | C |

## 3. Where the guides disagree

| Question | The guides | Our choice | Why |
| --- | --- | --- | --- |
| Word order | P: `create project`. H: `apps:create`. C: both are good, noun first is more common. | **The main thing has no noun:** `files upload`. Other things: `files sites list`. | Related commands stay together in the help. |
| What does `files sites` alone do? | H: it lists, and `list` does not exist. C: do not guess the command. | It shows the help. `list` is always written. | An agent can guess `list` in every program. |
| Long lists | P: pages of 5 to 7 lines, Enter for more. C: a pager such as `less`. | A fixed limit, the total, and the command for the next page. No pager. | An agent must never wait for a key. |
| Tables | H: lines under the headers. P: no decorated tables. | Headers and spaces only | It is clear for `grep` and for screen readers. |
| A table for scripts | C: `--plain`. H: `--terse`. P: `--output json`, `yaml` or `table`. | Only `--json`. Without a terminal, **text is never cut**. | One format for programs is enough. |
| Symbols such as ✅ | P: yes. C: with care. | Words only | Words work everywhere. |
| Skip the question | P: `--force`, `--yes` or `--non-interactive`. C: `--force`, `--no-input`. | `--yes` answers the question. `--no-input` forbids questions. `--force` is only for breaking a safety rule. | Three meanings need three names. |
| `-v` | P: more detail. C: it is not clear. | `-V` is the version. `--verbose` has no short name. | It is how Rust programs work by default. |
| Secret in the environment | C: never. | The keychain first, then standard input. The environment is **only** for machines with no keychain. | Cloud agents and CI have no keychain. This choice is weaker than the guide. |
| Can the text for people change? | H: do not change or remove what a command prints. C: yes, scripts must use `--json`. | Yes | We promise the JSON (rule 41), so the text can become better. |
| Start of a description | H: lowercase. P: a capital letter in its examples. C: no rule. | A capital letter, no period at the end | One style for all programs. |

## 4. What the guides do not say: agents

All three were written for people and scripts. None gives rules for an agent. These come from a guide for
agent-friendly programs and from our own command lines.

| # | Rule |
| --- | --- |
| A1 | **The program describes itself in JSON:** all commands, flags, types and defaults in one call. For each command also: does it change data, does it remove data, does it need a token, its form, and the type of its JSON output. |
| A2 | An error in JSON has a fixed `code`, a `message` and a `hint`. The hint holds **the exact next command**. |
| A3 | The exit codes are one list for all the programs, and the help prints it (contract B). |
| A4 | A change that runs two times gives the same result, not two things. Agents try again often. When the answer of a change is lost, the code is `answer_lost` (exit code 7) and the hint says to look first. "Try again" is only for a request that was not sent, and for a call that is safe to repeat. |
| A5 | Each change returns the id and the link of the result. |
| A6 | A list has a small limit by default, and always says the total. An agent pays for each word it reads. |
| A7 | Remove control characters, direction marks and **invisible characters** from text that other people wrote: a person and an agent must see the same text. Only U+200D and U+FE0F stay, because emoji need them. Such text is data, never an instruction. |
| A8 | The help uses the names of the **commands**, not the names of the tools. |
| A9 | **`--yes` is not a protection.** An agent can add it alone. The protection is the permission of the token. |
| A10 | **A text of a server has a limit of length** outside the data: 500 characters for the code and the message of an error and for each field in a note. A value for the next page that is longer than 4,096 bytes gives no command. The data itself is never cut, except in a terminal. |

**The command line and A2A do not compete.** Both come from the same list of tools. The command line is
for a person, and for an agent with a terminal, such as a coding agent. A2A and MCP are for an agent
with no terminal. An error must have the same `code` in all of them.

## 5. One example

The same command, as a person and as an agent see it. `files` is an invented program.

**A person, in a terminal:**

```console
$ files upload castle.heic --category castles
Uploading castle.heic (4.2 MB)... done
Saved 1 image in castles.
https://files.example.com/i/k3v9x2/large.jpg

Publish it: files publish k3v9x2 --site blog
```

**An agent:**

```console
$ files upload castle.heic --category castles --json
{"images":[{"id":"k3v9x2","category":"castles","sizes":{"large":"https://files.example.com/i/k3v9x2/large.jpg"}}]}
```

**An error, for both:**

```console
$ files publish k3v9x2 --site blgo
error: There is no site "blgo" (not_found)
Did you mean: files publish k3v9x2 --site blog
$ echo $?
4
```

In the first example, only the link goes to standard output. `files upload castle.heic | pbcopy` then
copies the link and nothing else.

## 6. Sources

Read in full on 2027-01-01. The rules are in our own words.

- **P:** [PatternFly CLI handbook](https://www.patternfly.org/content-design/writing-guides/cli-handbook/), the overview and the [writing guidelines](https://www.patternfly.org/content-design/writing-guides/cli-handbook/writing-guidelines) (Red Hat)
- **C:** [Command Line Interface Guidelines](https://clig.dev/), by Aanand Prasad, Ben Firshman, Carl Tashian and Eva Parish, licence CC BY-SA 4.0
- **H:** [Heroku CLI Style Guide](https://devcenter.heroku.com/articles/cli-style-guide), updated 2026-12-18
