//! Review 19c N5: `testkit::check` refuses a `TokenHelp::variable` that is
//! not a shell variable name, as the `curl` lines of `llms.txt` read it as
//! `${VARIABLE}` inside double quotes.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{Registry, Service, TokenHelp};
use common::REGISTRY;
use common::registry::Catalog;

fn with_variable(variable: &'static str) -> Result<(), Vec<String>> {
    check(variable, REGISTRY.tools)
}

fn check(
    variable: &'static str,
    tools: &'static [agent_surface::ToolDef<dyn Catalog>],
) -> Result<(), Vec<String>> {
    let service = Service {
        token: TokenHelp {
            variable,
            ..REGISTRY.service.token
        },
        ..REGISTRY.service
    };
    let registry: Registry<dyn Catalog> = Registry::new(service, tools);
    agent_surface::testkit::check(&registry)
}

#[test]
fn the_token_variable_is_a_shell_name() {
    for good in ["CATALOG_TOKEN", "_T", "token_2", "T"] {
        assert_eq!(with_variable(good), Ok(()), "{good}");
    }
    for bad in ["", "2TOKEN", "MY-TOKEN", "A B", "T}\"; id; \"", "TÖKEN"] {
        let found = with_variable(bad).unwrap_err();
        assert_eq!(
            found[0],
            format!(
                "the token variable {bad:?} is not a shell variable name \
                 (a-z, A-Z, 0-9 and _, not a digit first)"
            ),
            "{found:?}"
        );
    }
}

#[test]
fn a_registry_without_token_tools_does_not_use_the_variable() {
    // The first four tools of the catalog are public.
    assert_eq!(check("", &REGISTRY.tools[..4]), Ok(()));
}
