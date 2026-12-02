use serde::Serialize;
use serde_json::{Map, Value};

use crate::matcher::{MatchList, State, escape_segment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffState {
    Unchanged,
    Modified,
    Deleted,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub name: String,
    pub base: (String, Value),
    pub rev1: (String, Value),
    pub rev2: (String, Value),
    pub base_vs_rev1: DiffState,
    pub base_vs_rev2: DiffState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Winner {
    Base,
    Rev1,
    Rev2,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub status: bool,
    pub merged: Value,
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merger {
    pub state: State,
    pub matchlist: MatchList,
}

impl Merger {
    /// Create a new Merger object with three states
    pub fn new<V>(base: V, rev1: V, rev2: V) -> Result<Self, Box<dyn std::error::Error>>
    where
        V: Serialize,
    {
        let state = State::new(base, rev1, rev2)?;

        Ok(Self {
            state,
            matchlist: MatchList::default(),
        })
    }

    /// Get matchlist of the three states as the result
    pub fn generate_matchlist(&self) -> MatchList {
        let matchlist = self.state.get_matchlist();
        matchlist
    }

    /// Set a desired matchlist as the matchlist field
    pub fn set_matchlist(&mut self, matchlist: MatchList) {
        self.matchlist = matchlist;
    }

    /// Automatically generate and set the matchlist for the three states
    pub fn generate_and_set_matchlist(&mut self) {
        let matchlist = self.state.get_matchlist();
        self.matchlist = matchlist;
    }

    /// Merge states with matchlist present in the field `matchlist`
    pub fn merge(&mut self) -> MergeReport {
        if self.matchlist.entries.is_empty() {
            self.generate_and_set_matchlist();
        }

        self.merge_with_matchlist(self.matchlist.clone())
    }

    /// Merge states with a custom matchlist passed as a function argument
    pub fn merge_with_matchlist(&self, matchlist: MatchList) -> MergeReport {
        let mut conflicts: Vec<Conflict> = Vec::new();
        let mut merged: Map<String, Value> = Map::new();

        for entry in matchlist.entries {
            let (b_path, rev1_path, rev2_path) =
                (entry.base_path, entry.rev1_path, entry.rev2_path);
            let (b_keys, rev1_keys, rev2_keys) = (
                break_path(b_path),
                break_path(rev1_path),
                break_path(rev2_path),
            );
            let (b_val, rev1_val, rev2_val) = (
                get_value(&self.state.base, &b_keys),
                get_value(&self.state.rev1, &rev1_keys),
                get_value(&self.state.rev2, &rev2_keys),
            );

            match try_merge(b_val, rev1_val, rev2_val) {
                Ok((v, w)) => {
                    if v.is_some() {
                        let key_path = match w {
                            Winner::Base => &b_keys,
                            Winner::Rev1 => &rev1_keys,
                            Winner::Rev2 => &rev2_keys,
                        };
                        add_value(key_path.to_owned(), v.unwrap().to_owned(), &mut merged);
                    }
                }
                Err(mut c) => {
                    c.base.0 = join_keys(&b_keys);
                    c.rev1.0 = join_keys(&rev1_keys);
                    c.rev2.0 = join_keys(&rev2_keys);
                    conflicts.push(c);
                }
            }
        }

        let report = MergeReport {
            status: conflicts.is_empty(),
            merged: Value::Object(merged),
            conflicts,
        };
        report
    }
}

/// Break a path ("user.role") into ordered keys (["user", "role"])
fn break_path(key_path: Option<String>) -> Vec<String> {
    let Some(path) = key_path else {
        return Vec::new();
    };

    let mut keys = Vec::new();
    let mut cur = String::new();
    let mut chars = path.chars();

    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            '.' => keys.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    keys.push(cur);

    keys
}

/// Join a vector of keys into a single path
fn join_keys(keys: &[String]) -> String {
    keys.iter()
        .map(|k| escape_segment(k))
        .collect::<Vec<_>>()
        .join(".")
}

/// Get value from a json object by nested keys
fn get_value<'a>(obj: &'a Value, key_path: &'a [String]) -> Option<&'a Value> {
    if !obj.is_object() || key_path.is_empty() {
        return None;
    }

    let mut val = obj.get(key_path[0].clone());
    let mut i = 1;
    while val.is_some() && i < key_path.len() {
        val = val.unwrap().get(key_path[i].clone());
        i += 1;
    }

    val
}

/// Get the state of differences between values of two states
fn get_diff_state(base: Option<&Value>, other: Option<&Value>) -> DiffState {
    match (base, other) {
        (Some(_), None) => DiffState::Deleted,
        (None, Some(_)) => DiffState::Added,
        (None, None) => DiffState::Unchanged,
        (Some(v1), Some(v2)) => {
            if v1 == v2 {
                DiffState::Unchanged
            } else {
                DiffState::Modified
            }
        }
    }
}

/// Add given value at provided key path in the given Value object
fn add_value(key_path: Vec<String>, value: Value, obj: &mut Map<String, Value>) {
    let Some((leaf_key, parent_keys)) = key_path.split_last() else {
        return;
    };

    if parent_keys.is_empty() {
        obj.insert(leaf_key.clone(), value);
        return;
    }

    let first_key = &parent_keys[0];
    let first_entry = obj
        .entry(first_key.clone())
        .or_insert_with(|| Value::Object(Map::new()));
    if !first_entry.is_object() {
        *first_entry = Value::Object(Map::new());
    }

    let mut cur: &mut Value = first_entry;

    for segment in &parent_keys[1..] {
        let map = cur
            .as_object_mut()
            .expect("intermediate node should be a JSON object");
        cur = map
            .entry(segment.clone())
            .or_insert_with(|| Value::Object(Map::new()));

        if !cur.is_object() {
            *cur = Value::Object(Map::new());
        }
    }

    cur.as_object_mut()
        .expect("parent of leaf should be a JSON object")
        .insert(leaf_key.clone(), value);
}

/// Try merging two states and return the result (success/merge-able or failure/conflict-arose)
fn try_merge<'a>(
    base: Option<&'a Value>,
    rev1: Option<&'a Value>,
    rev2: Option<&'a Value>,
) -> Result<(Option<&'a Value>, Winner), Conflict> {
    let base_vs_rev1 = get_diff_state(base, rev1);
    let base_vs_rev2 = get_diff_state(base, rev2);

    match (base_vs_rev1, base_vs_rev2) {
        (DiffState::Unchanged, DiffState::Unchanged) => Ok((base.to_owned(), Winner::Base)),

        (DiffState::Modified, DiffState::Unchanged) => Ok((rev1.to_owned(), Winner::Rev1)),
        (DiffState::Unchanged, DiffState::Modified) => Ok((rev2.to_owned(), Winner::Rev2)),

        (DiffState::Modified, DiffState::Modified) => {
            let v1 = rev1.unwrap_or(&Value::Null);
            let v2 = rev2.unwrap_or(&Value::Null);

            if v1.is_null() && v2.is_null() {
                if base.is_some() {
                    return Ok((base.to_owned(), Winner::Base));
                } else {
                    return Ok((None, Winner::Base));
                }
            } else if v1 == v2 {
                return Ok((Some(v1), Winner::Rev1));
            } else {
                let conflict = Conflict {
                    name: String::from("Different modifications"),
                    base: (String::new(), base.unwrap_or(&Value::Null).to_owned()),
                    rev1: (String::new(), v1.to_owned()),
                    rev2: (String::new(), v2.to_owned()),
                    base_vs_rev1,
                    base_vs_rev2,
                };
                return Err(conflict);
            }
        }

        (DiffState::Added, DiffState::Added) => {
            let v1 = rev1.unwrap_or(&Value::Null);
            let v2 = rev2.unwrap_or(&Value::Null);

            if v1.is_null() && v2.is_null() {
                return Ok((None, Winner::Base));
            } else if v1 == v2 {
                return Ok((Some(v1), Winner::Rev1));
            } else {
                let conflict = Conflict {
                    name: String::from("Different additions"),
                    base: (String::new(), Value::Null),
                    rev1: (String::new(), v1.to_owned()),
                    rev2: (String::new(), v2.to_owned()),
                    base_vs_rev1,
                    base_vs_rev2,
                };
                return Err(conflict);
            }
        }

        (DiffState::Deleted, DiffState::Unchanged) => {
            let base_val = base.unwrap_or(&Value::Null).to_owned();
            let rev1_val = rev1.unwrap_or(&Value::Null).to_owned();
            let rev2_val = rev2.unwrap_or(&Value::Null).to_owned();

            let conflict = Conflict {
                name: String::from("Delete vs Unchanged"),
                base: (String::new(), base_val),
                rev1: (String::new(), rev1_val),
                rev2: (String::new(), rev2_val),
                base_vs_rev1,
                base_vs_rev2,
            };
            return Err(conflict);
        }
        (DiffState::Unchanged, DiffState::Deleted) => {
            let base_val = base.unwrap_or(&Value::Null).to_owned();
            let rev1_val = rev1.unwrap_or(&Value::Null).to_owned();
            let rev2_val = rev2.unwrap_or(&Value::Null).to_owned();

            let conflict = Conflict {
                name: String::from("Unchanged vs Deleted"),
                base: (String::new(), base_val),
                rev1: (String::new(), rev1_val),
                rev2: (String::new(), rev2_val),
                base_vs_rev1,
                base_vs_rev2,
            };
            return Err(conflict);
        }

        (DiffState::Deleted, DiffState::Modified) => {
            let base_val = base.unwrap_or(&Value::Null).to_owned();
            let rev1_val = rev1.unwrap_or(&Value::Null).to_owned();
            let rev2_val = rev2.unwrap_or(&Value::Null).to_owned();

            let conflict = Conflict {
                name: String::from("Delete vs Modify"),
                base: (String::new(), base_val),
                rev1: (String::new(), rev1_val),
                rev2: (String::new(), rev2_val),
                base_vs_rev1,
                base_vs_rev2,
            };
            return Err(conflict);
        }
        (DiffState::Modified, DiffState::Deleted) => {
            let base_val = base.unwrap_or(&Value::Null).to_owned();
            let rev1_val = rev1.unwrap_or(&Value::Null).to_owned();
            let rev2_val = rev2.unwrap_or(&Value::Null).to_owned();

            let conflict = Conflict {
                name: String::from("Modify vs Delete"),
                base: (String::new(), base_val),
                rev1: (String::new(), rev1_val),
                rev2: (String::new(), rev2_val),
                base_vs_rev1,
                base_vs_rev2,
            };
            return Err(conflict);
        }

        (DiffState::Deleted, DiffState::Deleted) => Ok((None, Winner::Base)),

        (DiffState::Added, DiffState::Unchanged) => Ok((rev1.to_owned(), Winner::Rev1)),
        (DiffState::Unchanged, DiffState::Added) => Ok((rev2.to_owned(), Winner::Rev2)),

        _ => Ok((None, Winner::Base)),
    }
}
