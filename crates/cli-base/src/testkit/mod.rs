//! For the tests of a program (feature `testkit`): a computer that is not
//! real, and a check of all commands.
//!
//! ```ignore
//! #[test]
//! fn the_commands_are_correct() {
//!     cli_base::testkit::check(&program()).unwrap();
//! }
//!
//! #[test]
//! fn the_status_names_the_server() {
//!     let run = Fake::new().run(&program(), ["files", "status"]);
//!     assert!(run.stdout.contains("https://files.example.com"));
//! }
//! ```

mod check;
mod fake;

pub use check::{check, example_args};
pub use fake::{Fake, Run};
