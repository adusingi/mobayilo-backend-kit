//! The commands that every program has.

pub(crate) mod commands;
pub(crate) mod completion;
mod doctor;
mod form;
mod login;
mod probe;
mod status;

use crate::app::App;
use crate::entry::Entry;

/// The built-in commands, in the order of the help.
pub(crate) fn entries(app: &App) -> Vec<Entry> {
    vec![
        login::login(app),
        login::logout(app),
        status::entry(app),
        doctor::entry(app),
        commands::entry(app),
        completion::entry(app),
    ]
}
