//! The example of the README is `examples/catalog.rs`, and its commands pass
//! the check of the testkit.
#![allow(clippy::unwrap_used, dead_code)]

#[path = "../examples/catalog.rs"]
mod catalog;

#[test]
fn the_readme_shows_the_example() {
    let source = include_str!("../examples/catalog.rs");
    let (_, code) = source.split_once("// README: begin\n").unwrap();
    let (code, _) = code.split_once("// README: end").unwrap();
    assert!(
        include_str!("../README.md").contains(code),
        "the README differs"
    );
}

#[test]
fn the_commands_are_correct() {
    let program = catalog::program();
    agent_cli::testkit::check(&program, &catalog::REGISTRY, catalog::COMMANDS).unwrap();
}
