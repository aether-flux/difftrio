use std::collections::HashMap;

use serde::Serialize;

#[derive(Debug, Clone)]
pub struct Conflict<V: Serialize> {
    pub msg: String,
    pub conflict: V,
}

#[derive(Debug, Clone)]
pub struct Report<V: Serialize> {
    pub status: bool,
    pub merged: V,
    pub conflicts: Vec<Conflict<V>>,
}
