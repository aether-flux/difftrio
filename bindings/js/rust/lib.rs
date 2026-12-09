use difftrio::{Merger, Conflict, DiffState};
use napi::bindgen_prelude::*;
use napi_derive::napi;
use serde_json::Value;

#[napi(string_enum = "UPPER_SNAKE")]
pub enum JsDiffState {
    Unchanged,
    Modified,
    Added,
    Deleted,
}

impl From<DiffState> for JsDiffState {
    fn from(state: DiffState) -> Self {
        match state {
            DiffState::Unchanged => Self::Unchanged,
            DiffState::Modified => Self::Modified,
            DiffState::Added => Self::Added,
            DiffState::Deleted => Self::Deleted,
        }
    }
}

#[napi(object)]
pub struct JsSideState {
    pub path: String,
    pub value: Value,
}

impl From<(String, Value)> for JsSideState {
    fn from((path, value): (String, Value)) -> Self {
        Self { path, value }
    }
}

#[napi(object)]
pub struct JsConflict {
    pub name: String,
    pub base: JsSideState,
    pub rev1: JsSideState,
    pub rev2: JsSideState,
    pub base_vs_rev1: JsDiffState,
    pub base_vs_rev2: JsDiffState,
}

impl From<Conflict> for JsConflict {
    fn from(c: Conflict) -> Self {
        Self {
            name: c.name,
            base: c.base.into(),
            rev1: c.rev1.into(),
            rev2: c.rev2.into(),
            base_vs_rev1: c.base_vs_rev1.into(),
            base_vs_rev2: c.base_vs_rev2.into(),
        }
    }
}

#[napi(object)]
pub struct JsMergeResult {
    pub status: bool,
    pub merged: Value,
    pub conflicts: Vec<JsConflict>,
}

#[napi]
pub struct JsMerger {
    inner: Merger,
}

#[napi]
impl JsMerger {
    #[napi(constructor)]
    pub fn new(base: Value, rev1: Value, rev2: Value) -> Result<Self> {
        let inner = Merger::new(base, rev1, rev2)
            .map_err(|e| Error::new(Status::GenericFailure, format!("{e:?}")))?;
        Ok(Self { inner })
    }

    #[napi]
    pub fn merge(&mut self) -> JsMergeResult {
        let report = self.inner.merge();
        JsMergeResult {
            status: report.status,
            merged: report.merged,
            conflicts: report.conflicts.into_iter().map(JsConflict::from).collect(),
        }
    }
}
