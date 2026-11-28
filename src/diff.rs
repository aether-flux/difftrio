use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct State {
    base: Value,
    rev1: Value,
    rev2: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchKind {
    /// Exact same key/path in all states
    ExactKey,
    /// Matched by similarity or signature despite key rename
    Renamed { similarity: u16 },
    /// Present in only one or two states (added/deleted)
    Unmatched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchEntry {
    /// Logical path in 'base' (e.g. "obj1" or "arr1")
    pub base_path: Option<String>,
    /// Logical path in 'rev1' (e.g. "obj1" or "arr1")
    pub rev1_path: Option<String>,
    /// Logical path in 'rev2' (e.g. "obj1" or "arr1")
    pub rev2_path: Option<String>,
    pub kind: MatchKind,
}

impl MatchEntry {
    pub fn new() -> Self {
        Self {
            base_path: None,
            rev1_path: None,
            rev2_path: None,
            kind: MatchKind::Unmatched,
        }
    }

    pub fn base(&mut self, key: &String) {
        self.base_path = Some(key.to_owned());
    }

    pub fn rev1(&mut self, key: &String) {
        self.rev1_path = Some(key.to_owned());
    }

    pub fn rev2(&mut self, key: &String) {
        self.rev2_path = Some(key.to_owned());
    }

    pub fn set_kind(&mut self, kind: MatchKind) {
        self.kind = kind;
    }
}

#[derive(Debug, Clone, Default)]
pub struct MatchList {
    pub entries: Vec<MatchEntry>,
}

impl MatchList {
    pub fn push_entry(&mut self, entry: MatchEntry) {
        self.entries.push(entry);
    }
}

impl State {
    /// Create a new object with three state objects (base, rev1, rev2)
    pub fn new<V>(base: V, rev1: V, rev2: V) -> anyhow::Result<Self>
    where
        V: Serialize,
    {
        let base_val: Value = serde_json::to_value(&base)?;
        let rev1_val: Value = serde_json::to_value(&rev1)?;
        let rev2_val: Value = serde_json::to_value(&rev2)?;

        if !base_val.is_object() || !rev1_val.is_object() || !rev2_val.is_object() {
            anyhow::bail!("base, rev1, rev2 must be objects");
        }

        Ok(Self {
            base: base_val,
            rev1: rev1_val,
            rev2: rev2_val,
        })
    }

    /// Generate the MatchList to determine which keys correspond to each other across the three states
    pub fn get_matchlist(&self) -> MatchList {
        let mut matchlist = MatchList::default();
        let mut base_keys: BTreeSet<String> = BTreeSet::new();
        let mut rev1_keys: BTreeSet<String> = BTreeSet::new();
        let mut rev2_keys: BTreeSet<String> = BTreeSet::new();

        self.base.as_object().unwrap().keys().for_each(|k| {
            base_keys.insert(k.to_owned());
        });
        self.rev1.as_object().unwrap().keys().for_each(|k| {
            rev1_keys.insert(k.to_owned());
        });
        self.rev2.as_object().unwrap().keys().for_each(|k| {
            rev2_keys.insert(k.to_owned());
        });
        let mut matched_keys: Vec<String> = Vec::new();

        // Exact key matches (key present in all three states)
        for base_key in &base_keys {
            let in_rev1 = rev1_keys.contains(base_key);
            let in_rev2 = rev2_keys.contains(base_key);

            if in_rev1 && in_rev2 {
                let mut entry = MatchEntry::new();

                entry.base(base_key);
                entry.rev1(base_key);
                entry.rev2(base_key);
                entry.set_kind(MatchKind::ExactKey);

                matchlist.push_entry(entry);
                matched_keys.push(base_key.to_owned());
            }
        }

        for key in matched_keys {
            base_keys.remove(&key);
            rev1_keys.remove(&key);
            rev2_keys.remove(&key);
        }

        matchlist
    }
}

fn similarity(v1: Value, v2: Value) -> f32 {
    if v1.is_array() && v2.is_array() {
        let v1_arr: BTreeSet<Value> = BTreeSet::from(v1.as_array().unwrap());
        let v2_arr: BTreeSet<Value> = BTreeSet::from(v2.as_array().unwrap());
        let maxarr = if v1_arr.len() > v2_arr.len() {
            v1_arr
        } else {
            v2_arr
        };

        for i in maxarr {
            // TODO
        }
    }

    0.0
}
