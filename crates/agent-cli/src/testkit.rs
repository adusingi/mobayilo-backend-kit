//! For the tests of a program (feature `testkit`): a check of the commands
//! against the registry.

use agent_surface::Registry;
use cli_base::Program;

use crate::command::{Paging, ToolCommand};
use crate::prepared::{Prepared, prepare};
use crate::{mistakes, schema};

/// Checks `program`, which [`add_tools`](crate::add_tools) made with the same
/// `registry` and `commands`; every problem found, in plain words, or `Ok`.
///
/// - Each [`ToolCommand`] names a tool of the registry, and input and output
///   fields that this tool has.
/// - A command can give every input of its tool.
/// - No two tools have the same words, and none has the words of a command or
///   the flag that every program has.
/// - Each tool has its command in the program.
/// - All that [`cli_base::testkit::check`] checks: each example parses as its
///   own command, each group has a line of help, no argument takes a secret.
///
/// The registry itself has its own check, `agent_surface::testkit::check`.
///
/// # Errors
/// The list of problems, one on each line.
pub fn check<B: ?Sized + 'static>(
    program: &Program,
    registry: &Registry<B>,
    commands: &[ToolCommand],
) -> Result<(), String> {
    let all = prepare(program.app(), registry, commands);
    let mistakes = mistakes::find(program.app(), &all, commands);
    let mut problems: Vec<String> = mistakes
        .iter()
        .map(|m| format!("{}: {}", m.tool, m.what))
        .collect();
    for one in &all {
        let name = one.tool.name;
        answer(one, &mut problems);
        let found = program.entries().any(|e| e.words().join(" ") == one.words);
        if !found && !mistakes.iter().any(|m| m.tool == name) {
            problems.push(format!(
                "{name}: the program has no command `{}`",
                one.words
            ));
        }
    }
    if let Err(more) = cli_base::testkit::check(program) {
        problems.push(more);
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The fields of the answer that the product names.
fn answer<B: ?Sized>(one: &Prepared<B>, problems: &mut Vec<String>) {
    let root = one.tool.output_schema();
    let root = root.as_value();
    let records = schema::records(root);
    let name = one.tool.name;
    for column in one.command.columns {
        if !records.iter().any(|node| schema::has(root, node, column)) {
            problems.push(format!(
                "{name}: no list in the answer has the field `{column}`"
            ));
        }
    }
    let output = one.command.paging.map(Paging::output);
    if let Some(field) = output.filter(|field| !schema::has(root, root, field)) {
        problems.push(format!("{name}: the answer has no field `{field}`"));
    }
}
