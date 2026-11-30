//! Orchestration (like Orca's): Runs, Tasks with dependencies, Dispatches (one attempt of a task on a worker pane),
//! mail to the coordinator and the workers, and decision Gates. `engine` and `mail` hold the rules and do no I/O (the
//! caller passes the time); `store` keeps the state in `orchestration.json`. See plans/261130-1130-orchestration-like-orca.

pub mod engine;
pub mod handle;
pub mod mail;
pub mod model;
pub mod preamble;
pub mod store;
pub mod supervisor;

#[cfg(test)]
mod tests;
