//! What does the work. Each package gets its own copy of the repository, on its own branch.
//! Its steps run there, and what happened is added to the log beside its file: that log is
//! the only state, so swarmit can stop at any time and go on from it.
//!
//! Three rules hold whatever a project's processes say. Nothing that can't be undone is ever
//! started a second time without a person. An agent never gets the secrets of a target. And
//! what an agent changes outside its package's paths is thrown away.

mod agent;
mod child;
mod git;
mod land;
mod log;
mod project;
mod runner;
mod runs;
mod settings;
mod write;

pub use git::FileChange;
pub use land::{Landing, land};
pub use project::{NewProject, init, start};
pub use runner::{Act, Change, Quota, Runner, Standing};
pub use runs::{Kind, Line, Run};
pub use settings::{Setting, Settings, TextChange, TextFile, change, texts};
pub use write::{Draft, create, edit, signal};

/// The exit code of a command that could not do its work, for a reason trying again would not
/// change: `EX_TEMPFAIL`. A person is asked, instead of an agent being sent back.
pub const ASK: i32 = 75;
