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
    let empty = Obj::new();
    let mut claimed: [BTreeSet<&String>; 3] = Default::default();
    let mut groups: Vec<(Keys, u16)> = Vec::new();

    // Exact key matches
    for b_key in objs[0].keys() {
        let mut keys: Keys = [Some(b_key.clone()), None, None];
        for i in 1..=2 {
            if objs[i].contains_key(b_key) {
                keys[i] = Some(b_key.clone());
                claimed[i].insert(b_key);
            }
        }

        groups.push((keys, 0));
    }

    // Best similarity match among unclaimed keys (base keys missing in rev1/rev2)
    for i in 1..=2 {
        let mut cands: Vec<(f32, usize, &String)> = Vec::new();
        for (gi, (g, _)) in groups.iter().enumerate() {
            if g[i].is_some() {
                continue;
            }

            let base_val = objs[0].get(g[0].as_ref().unwrap()).unwrap();
            for (k, v) in objs[i] {
                if claimed[i].contains(k) {
                    continue;
                }

                let s = similarity(base_val, v);
                if s >= THRESHOLD {
                    cands.push((s, gi, k));
                }
            }
        }

        cands.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (s, gi, k) in cands {
            if groups[gi].0[i].is_some() || claimed[i].contains(k) {
                continue;
            }

            groups[gi].0[i] = Some(k.clone());
            groups[gi].1 = groups[gi].1.max((s * 100.0) as u16);
            claimed[i].insert(k);
        }
    }

    // Leftovers in rev1/rev2 (not in base)
    let left1: Vec<&String> = objs[1]
        .keys()
        .filter(|k| !claimed[1].contains(*k))
        .collect();
    let mut left2: Vec<&String> = objs[2]
        .keys()
        .filter(|k| !claimed[2].contains(*k))
        .collect();

    for k1 in left1 {
        let pos = left2.iter().position(|k2| *k2 == k1).or_else(|| {
            left2
                .iter()
                .enumerate()
                .map(|(j, k2)| (j, similarity(&objs[1][k1], &objs[2][*k2])))
                .filter(|&(_, s)| s >= THRESHOLD)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(j, _)| j)
        });
        let mut keys: Keys = [None, Some(k1.clone()), None];
        let mut sim = 0u16;

        if let Some(j) = pos {
            let k2 = left2.remove(j);
            sim = (similarity(&objs[1][k1], &objs[2][k2]) * 100.0) as u16;
            keys[2] = Some(k2.clone());
        }

        groups.push((keys, sim));
    }
    for k2 in left2 {
        groups.push(([None, None, Some(k2.clone())], 0));
    }

    // Recurse into matched objects
    for (keys, group_sim) in groups {
        let sim = inherited_sim.max(group_sim);

        let vals: [Option<&Value>; 3] =
            [0usize, 1, 2].map(|i| keys[i].as_ref().and_then(|k| objs[i].get(k)));
        let paths: Keys = [0usize, 1, 2].map(|i| match (&prefix[i], &keys[i]) {
            (Some(p), Some(k)) => Some(join_path(p, k)),
            _ => None,
        });

        let present = vals.iter().flatten().count();
        let all_objects = vals.iter().flatten().all(|v| v.is_object());

        if present >= 2 && all_objects {
            let sub = [0usize, 1, 2].map(|i| vals[i].and_then(|v| v.as_object()).unwrap_or(&empty));
            let before = out.len();
            match_objects(sub, &paths, sim, out);

            if out.len() == before {
                // eg all {}, nothing deeper
                out.push(make_entry(&paths, sim));
            }
        } else {
            out.push(make_entry(&paths, sim));
        }
    }
}

fn similarity(v1: &Value, v2: &Value) -> f32 {
    match (v1, v2) {
        (Value::Array(a), Value::Array(b)) => jaccard(a, b),
        (Value::Object(a), Value::Object(b)) => jaccard(&flatten_obj(a), &flatten_obj(b)),
        _ => 0.0,
    }
}

fn dedup<T: PartialEq>(xs: &[T]) -> Vec<&T> {
    let mut out: Vec<&T> = Vec::new();
    for x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }

    out
}

fn jaccard<T: PartialEq>(a: &[T], b: &[T]) -> f32 {
    let s1 = dedup(a);
    let s2 = dedup(b);

    if s1.is_empty() && s2.is_empty() {
        return 1.0;
    }

    let inter = s1.iter().filter(|x| s2.contains(*x)).count();
    let union = s1.len() + s2.len() - inter;
    inter as f32 / union as f32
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
