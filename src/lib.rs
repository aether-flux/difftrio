mod matcher;
mod merger;

pub use matcher::{MatchEntry, MatchKind, MatchList, State};
pub use merger::{Conflict, DiffState, MergeReport, Merger};
