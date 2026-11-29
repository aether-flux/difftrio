use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Map, Value, json};

type Obj = Map<String, Value>;
type Keys = [Option<String>; 3];

const THRESHOLD: f32 = 0.75;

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

    pub fn push_vec(&mut self, entry_vec: &mut Vec<MatchEntry>) {
        self.entries.append(entry_vec);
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

        let objs = [
            self.base.as_object().unwrap(),
            self.rev1.as_object().unwrap(),
            self.rev2.as_object().unwrap(),
        ];

        let root: Keys = [
            Some(String::new()),
            Some(String::new()),
            Some(String::new()),
        ];
        match_objects(objs, &root, 0, &mut matchlist.entries);

        // let mut entry_vec = diff(&self.base, &self.rev1, &self.rev2);
        // matchlist.push_vec(&mut entry_vec);

        matchlist
    }
}

fn join_path(prefix: &str, segment: &str) -> String {
    if prefix.is_empty() {
        segment.to_owned()
    } else {
        format!("{prefix}.{segment}")
    }
}

fn classify(paths: &Keys, sim: u16) -> MatchKind {
    let present: Vec<&String> = paths.iter().flatten().collect();
    let all_same = present.windows(2).all(|w| w[0] == w[1]);

    if present.len() == 3 && all_same {
        MatchKind::ExactKey
    } else if present.len() >= 2 && !all_same {
        MatchKind::Renamed { similarity: sim }
    } else {
        MatchKind::Unmatched
    }
}

fn make_entry(paths: &Keys, sim: u16) -> MatchEntry {
    MatchEntry {
        base_path: paths[0].clone(),
        rev1_path: paths[1].clone(),
        rev2_path: paths[2].clone(),
        kind: classify(paths, sim),
    }
}

fn match_objects(objs: [&Obj; 3], prefix: &Keys, inherited_sim: u16, out: &mut Vec<MatchEntry>) {
    // TODO
}

fn diff_with_prefix(base: &Value, rev1: &Value, rev2: &Value, prefix: &str) -> Vec<MatchEntry> {
    let mut base_keys: BTreeSet<String> = BTreeSet::new();
    let mut rev1_keys: BTreeSet<String> = BTreeSet::new();
    let mut rev2_keys: BTreeSet<String> = BTreeSet::new();

    base.as_object().unwrap().keys().for_each(|k| {
        base_keys.insert(k.to_owned());
    });
    rev1.as_object().unwrap().keys().for_each(|k| {
        rev1_keys.insert(k.to_owned());
    });
    rev2.as_object().unwrap().keys().for_each(|k| {
        rev2_keys.insert(k.to_owned());
    });

    let mut entry_vec = Vec::new();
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

            entry_vec.push(entry);
            matched_keys.push(base_key.to_owned());
        }
    }

    for key in matched_keys {
        base_keys.remove(&key);
        rev1_keys.remove(&key);
        rev2_keys.remove(&key);
    }

    let mut claimed_rev1: Vec<String> = Vec::new();
    let mut claimed_rev2: Vec<String> = Vec::new();
    matched_keys = Vec::new();
    for b_key in &base_keys {
        let mut entry = MatchEntry::new();
        let mut global_maxsim = 0f32;

        entry.base(b_key);
        matched_keys.push(b_key.clone());

        // Handle keys in rev1
        if rev1_keys.contains(b_key) && !claimed_rev1.contains(b_key) {
            entry.rev1(b_key);
            claimed_rev1.push(b_key.to_owned());
        } else {
            let mut maxsim = 0f32;
            let mut maxkey = String::from("");

            for r1_key in &rev1_keys {
                if claimed_rev1.contains(&r1_key) {
                    continue;
                }

                let base_val = base.as_object().unwrap().get(b_key);
                let rev1_val = rev1.as_object().unwrap().get(r1_key);

                if base_val.is_some() && rev1_val.is_some() {
                    let sim =
                        similarity(base_val.unwrap().to_owned(), rev1_val.unwrap().to_owned());
                    if sim >= maxsim {
                        maxsim = sim;
                        maxkey = r1_key.to_owned();
                    }
                }
            }
            if maxsim >= THRESHOLD {
                entry.rev1(&maxkey);
                global_maxsim = global_maxsim.max(maxsim);
                claimed_rev1.push(maxkey.to_owned());
            }
        }

        // Handle keys in rev2
        if rev2_keys.contains(b_key) && !claimed_rev2.contains(b_key) {
            entry.rev2(b_key);
            claimed_rev2.push(b_key.to_owned());
        } else {
            let mut maxsim = 0f32;
            let mut maxkey = String::from("");

            for r2_key in &rev2_keys {
                if claimed_rev2.contains(&r2_key) {
                    continue;
                }

                let base_val = base.as_object().unwrap().get(b_key);
                let rev2_val = rev2.as_object().unwrap().get(r2_key);

                if base_val.is_some() && rev2_val.is_some() {
                    let sim =
                        similarity(base_val.unwrap().to_owned(), rev2_val.unwrap().to_owned());
                    if sim >= maxsim {
                        maxsim = sim;
                        maxkey = r2_key.to_owned();
                    }
                }
            }
            if maxsim >= THRESHOLD {
                entry.rev2(&maxkey);
                global_maxsim = global_maxsim.max(maxsim);
                claimed_rev2.push(maxkey.to_owned());
            }
        }

        // Determine MatchKind
        if entry.rev1_path == Some(b_key.to_owned()) && entry.rev2_path == Some(b_key.to_owned()) {
            entry.set_kind(MatchKind::ExactKey);
        } else if entry.rev1_path.is_some() || entry.rev2_path.is_some() {
            entry.set_kind(MatchKind::Renamed {
                similarity: (global_maxsim * 100f32) as u16,
            });
        } else {
            entry.set_kind(MatchKind::Unmatched);
        }

        entry_vec.push(entry);
    }

    for key in matched_keys {
        base_keys.remove(&key);
    }
    for key in claimed_rev1 {
        rev1_keys.remove(&key);
    }
    for key in claimed_rev2 {
        rev2_keys.remove(&key);
    }

    // Handle remaining rev1 and rev2 keys
    if !rev1_keys.is_empty() {
        for r1_key in rev1_keys {
            let mut entry = MatchEntry::new();
            entry.rev1(&r1_key);
            entry.set_kind(MatchKind::Unmatched);
            entry_vec.push(entry);
        }
    }

    if !rev2_keys.is_empty() {
        for r2_key in rev2_keys {
            let mut entry = MatchEntry::new();
            entry.rev2(&r2_key);
            entry.set_kind(MatchKind::Unmatched);
            entry_vec.push(entry);
        }
    }

    entry_vec
}

fn similarity(v1: Value, v2: Value) -> f32 {
    let mut score: f32 = 0f32;

    if v1.is_array() && v2.is_array() {
        let v1_arr = v1.as_array().unwrap();
        let v2_arr = v2.as_array().unwrap();
        score = jaccard_array(v1_arr, v2_arr);
    } else if v1.is_object() && v2.is_object() {
        let v1_obj = v1.as_object().unwrap();
        let v2_obj = v2.as_object().unwrap();

        let v1_arr = flatten_obj(v1_obj);
        let v2_arr = flatten_obj(v2_obj);
        score = jaccard_flatten(&v1_arr, &v2_arr);
    }

    score
}

fn jaccard_array(v1: &[Value], v2: &[Value]) -> f32 {
    let mut set1: Vec<&Value> = Vec::new();
    for item in v1 {
        if !set1.contains(&item) {
            set1.push(item);
        }
    }

    let mut set2: Vec<&Value> = Vec::new();
    for item in v2 {
        if !set2.contains(&item) {
            set2.push(item);
        }
    }

    if set1.is_empty() && set2.is_empty() {
        return 1.0;
    }

    let (mut inter, mut union) = (0usize, set2.len());
    for item in &set1 {
        if set2.contains(item) {
            inter += 1;
        } else {
            union += 1;
        }
    }

    if union == 0 {
        return 0.0;
    } else {
        return inter as f32 / union as f32;
    }
}

fn flatten_obj(obj: &Map<String, Value>) -> Vec<(String, Value)> {
    let mut entries: Vec<(String, Value)> = Vec::new();

    for (k, v) in obj {
        match v {
            Value::Object(nested) => {
                for (f_key, f_val) in flatten_obj(nested) {
                    entries.push((format!("{k}.{f_key}"), f_val));
                }
            }
            _ => entries.push((k.clone(), v.clone())),
        }
    }

    entries
}

fn jaccard_flatten(v1: &Vec<(String, Value)>, v2: &Vec<(String, Value)>) -> f32 {
    let mut set1: Vec<&(String, Value)> = Vec::new();
    for item in v1 {
        if !set1.contains(&item) {
            set1.push(item);
        }
    }

    let mut set2: Vec<&(String, Value)> = Vec::new();
    for item in v2 {
        if !set2.contains(&item) {
            set2.push(item);
        }
    }

    if set1.is_empty() && set2.is_empty() {
        return 1.0;
    }

    let (mut inter, mut union) = (0usize, set2.len());
    for item in &set1 {
        if set2.contains(item) {
            inter += 1;
        } else {
            union += 1;
        }
    }

    if union == 0 {
        return 0.0;
    } else {
        return inter as f32 / union as f32;
    }
}
