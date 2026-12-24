//! One module per command.

pub mod assets;
pub mod build;
pub mod clean;
pub mod format;
mod format_order;
pub mod init;
pub mod lint;
pub mod migrate;
pub mod model;
pub mod review;
pub mod schema;
pub mod theme;
pub mod unnumber;
pub mod update;
pub mod verify;
pub mod watch;

mod rewrite;
