//! The rules and the state of the software factory. The `factory` command and the desktop app both use it.

pub mod activity;
pub mod board;
pub mod config;
pub mod engine;
pub mod follow;
pub mod git;
pub mod github;
pub mod guard;
pub mod models;
pub mod project;
pub mod review;
pub mod rules;
pub mod run;
pub mod state;
pub mod text;
pub mod tickets;
pub mod time;
pub mod tokens;
pub mod watch;

/// An error is one sentence that says what is wrong and, if it can, how to go on.
pub type Result<T> = std::result::Result<T, String>;

pub fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}
