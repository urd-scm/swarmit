//! The shape of a factory, read from files.
//!
//! The engine knows four things and nothing else: a **package** is a unit of work, a
//! **process** is an ordered list of steps, a **step** says who does what, and **evidence**
//! is the named fact that lets a step end. What the steps are, their order and what proves
//! them belong to each project, in its `factory.toml`.
//!
//! [`Factory::load`] reads a folder and gives everything at once: the processes, where each
//! package stands and why, and what is wrong with the files. Nothing here writes, runs or
//! schedules anything.

mod check;
mod files;
mod glob;
mod load;
mod model;
mod state;
pub mod templates;

pub use glob::allows;
pub use load::LoadError;
pub use model::*;
