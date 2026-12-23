//! The neutral registry of `tests/` (a catalog of items), loaded once for
//! the unit tests of the crate.

// The in-memory backend of the registry is for the integration tests.
#[allow(dead_code)]
#[path = "../tests/common/registry.rs"]
pub(crate) mod registry;
#[path = "../tests/common/types.rs"]
pub(crate) mod types;
