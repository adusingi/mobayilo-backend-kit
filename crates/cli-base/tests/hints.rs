//! The hint after a wrong command line: the whole command, ready to run.
#![allow(clippy::unwrap_used)]

mod common;

use std::ffi::OsString;

use cli_base::Entry;
use cli_base::clap::{Arg, ArgAction, value_parser};
use cli_base::testkit::Fake;
use common::{TOKEN, program};

const SERVER: &str = "https://files.example.com";

/// The last line of the error for these arguments.
fn hint(args: &[&str]) -> String {
    hint_of(args.iter().map(OsString::from).collect())
}

fn hint_of(args: Vec<OsString>) -> String {
    let mode = Arg::new("mode").long("mode").value_parser(["fast", "slow"]);
    let on = Arg::new("on")
        .long("on")
        .value_parser(value_parser!(bool))
        .num_args(0..=1)
        .require_equals(true)
        .default_missing_value("true");
    let tags = Arg::new("tags").long("tags").action(ArgAction::Append);
    let pack = Entry::new("pack", "Pack", |_, _| Ok(()))
        .arg(mode)
        .arg(on)
        .arg(tags);
    let all = [vec![OsString::from("files")], args].concat();
    let result = Fake::new().run(&program(SERVER).command(pack), all);
    assert_eq!(result.exit, 2, "{result:?}");
    result.stderr.lines().last().unwrap().to_owned()
}

#[test]
fn the_hint_is_the_whole_command() {
    for (args, want) in [
        (
            &["rename", "1", "--titel", "a b", "--dry-run"][..],
            "files rename 1 --title 'a b' --dry-run",
        ),
        (
            &["rename", "1", "--titel=a b"],
            "files rename 1 --title='a b'",
        ),
        (&["pack", "--mode", "fsat"], "files pack --mode fast"),
        (&["pack", "--mode=fsat"], "files pack --mode=fast"),
        (
            &["pack", "--tags", "fsat", "--mode", "fsat"],
            "files pack --tags fsat --mode fast",
        ),
        // The value of a flag is not a word of the command.
        (
            &["--server", "https://login", "lst"],
            "files --server https://login list",
        ),
        (&["--server", "lst", "lst"], "files --server lst list"),
        (
            &["sites", "--server", "delete", "delte"],
            "files sites --server delete delete",
        ),
    ] {
        assert_eq!(hint(args), format!("Did you mean: {want}"), "{args:?}");
    }
    assert_eq!(
        hint(&["--server", "login", "list", "more"]),
        "See: files list --help"
    );
    assert_eq!(hint(&["nothing", "login"]), "See: files --help");
}

#[test]
fn a_value_that_needs_an_equals_sign_gets_it() {
    for (args, want) in [
        (
            &["rename", "1", "--title", "-5"][..],
            "files rename 1 --title=-5",
        ),
        (
            &["pack", "--on", "false", "--mode", "fast"],
            "files pack --on=false --mode fast",
        ),
    ] {
        let want = format!("Use = before this value: {want}");
        assert_eq!(hint(args), want, "{args:?}");
    }
    assert_eq!(hint(&["pack", "--on", "maybe"]), "See: files pack --help");
    // `--` is no flag.
    assert_eq!(hint(&["pack", "--", "--cod"]), "See: files pack --help");
}

#[test]
fn a_secret_in_the_command_is_not_repeated() {
    let command = hint(&["rename", TOKEN, "--titel", "x"]);
    assert!(command.starts_with("Did you mean: files rename"));
    assert!(!command.contains("SECRET"), "{command}");
    for server in [
        "https://me:PASSWORD@files.example",
        "me:PASSWORD@files.example",
    ] {
        for args in [
            &["--server", server, "lst"][..],
            &["lst", &format!("--server={server}")],
        ] {
            assert_eq!(hint(args), "Did you mean: files list");
        }
    }
    // An `@` in another value is no password.
    assert_eq!(
        hint(&["rename", "1", "--titel", "me@files.example"]),
        "Did you mean: files rename 1 --title me@files.example"
    );
}

#[test]
fn a_value_that_no_shell_line_can_hold_gives_the_short_hint() {
    let short = "Did you mean: files rename --title";
    assert_eq!(hint(&["rename", "1", "--titel", "a\u{1b}b"]), short);
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let mut args: Vec<OsString> = ["rename", "--titel", "x"].map(OsString::from).into();
        args.insert(1, OsString::from_vec(vec![b'a', 0xff]));
        let found = hint_of(args);
        assert!(found == short || found.starts_with("See: "), "{found}");
    }
}
