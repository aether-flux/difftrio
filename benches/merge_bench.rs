use std::hint::black_box;
use std::sync::Mutex;
use std::time::Duration;

use criterion::measurement::WallTime;
use criterion::{
    BatchSize, BenchmarkGroup, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main,
};
use difftrio::{MatchKind, MatchList, Merger};
use serde_json::{Map, Value, json};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    fn chance(&mut self, p: f64) -> bool {
        ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64) < p
    }

    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len())]
    }
}

const WORDS: [&str; 32] = [
    "task", "merge", "engine", "review", "deploy", "login", "cache", "index", "schema", "build",
    "test", "browser", "export", "import", "report", "queue", "worker", "config", "token", "retry",
    "latency", "billing", "search", "upload", "sync", "audit", "metrics", "rollout", "cleanup",
    "migrate", "parser", "render",
];
const PRIORITIES: [&str; 4] = ["LOW", "MEDIUM", "HIGH", "URGENT"];
const STATUSES: [&str; 4] = ["INCOMPLETE", "IN_PROGRESS", "IN_REVIEW", "COMPLETE"];
const OWNERS: [&str; 6] = ["amartya", "riya", "dev", "sam", "kavya", "noah"];
const COMPONENTS: [&str; 5] = ["cli", "web", "api", "storage", "auth"];
const FIELDS: [&str; 10] = [
    "title",
    "description",
    "due",
    "priority",
    "status",
    "estimate",
    "owner",
    "sprint",
    "component",
    "severity",
];

fn sentence(rng: &mut Rng, words: usize) -> String {
    let mut out = String::new();
    for i in 0..words {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(rng.pick(&WORDS));
    }
    out
}

fn field_name(i: usize) -> String {
    match FIELDS.get(i) {
        Some(name) => name.to_string(),
        None => format!("field_{i:03}"),
    }
}

fn scalar(rng: &mut Rng, i: usize) -> Value {
    match i {
        0 => json!(sentence(rng, 3)),
        1 => json!(sentence(rng, 12)),
        2 => {
            let (m, d) = (1 + rng.below(12), 1 + rng.below(28));
            json!(format!("2026-{m:02}-{d:02}"))
        }
        3 => json!(rng.pick(&PRIORITIES)),
        4 => json!(rng.pick(&STATUSES)),
        5 => json!(rng.below(40)),
        6 => json!(rng.pick(&OWNERS)),
        7 => json!(format!("S{}", rng.below(30))),
        8 => json!(rng.pick(&COMPONENTS)),
        9 => json!(rng.below(5)),
        _ => json!(sentence(rng, 2)),
    }
}

#[derive(Clone, Copy)]
struct Shape {
    records: usize,
    scalars: usize,
    depth: usize,
    array_len: usize,
}

fn record(rng: &mut Rng, scalars: usize, depth: usize, array_len: usize) -> Value {
    let mut m = Map::new();
    for i in 0..scalars {
        m.insert(field_name(i), scalar(rng, i));
    }
    if array_len > 0 {
        let refs: Vec<Value> = (0..array_len)
            .map(|_| json!(rng.below(1_000_000)))
            .collect();
        m.insert("refs".into(), Value::Array(refs));
    }
    if depth > 0 {
        m.insert(
            "meta".into(),
            record(rng, scalars.div_ceil(2).max(2), depth - 1, 0),
        );
    }
    Value::Object(m)
}

fn new_record(rng: &mut Rng, shape: Shape) -> Value {
    record(rng, shape.scalars, shape.depth, shape.array_len)
}

fn project_doc(rng: &mut Rng, shape: Shape) -> Value {
    let mut tasks = Map::new();
    for i in 0..shape.records {
        tasks.insert(format!("PROJ-{i:05}"), new_record(rng, shape));
    }
    let description = sentence(rng, 8);
    json!({
        "project": "PROJ",
        "description": description,
        "tasks": Value::Object(tasks),
    })
}

fn flat_doc(rng: &mut Rng, keys: usize) -> Value {
    let mut m = Map::new();
    for i in 0..keys {
        let t = i % 10;
        m.insert(format!("setting_{i:05}"), scalar(rng, t));
    }
    Value::Object(m)
}

#[derive(Clone, Copy)]
struct Edits {
    modify: f64,
    contention: f64,
    add: f64,
    delete: f64,
    rename: f64,
    edit_renamed: bool,
}

const NONE: Edits = Edits {
    modify: 0.0,
    contention: 0.0,
    add: 0.0,
    delete: 0.0,
    rename: 0.0,
    edit_renamed: false,
};

const TYPICAL: Edits = Edits {
    modify: 0.08,
    contention: 0.10,
    add: 0.02,
    delete: 0.01,
    rename: 0.01,
    edit_renamed: false,
};

fn edit_leaf(rng: &mut Rng, v: &mut Value, hot: bool, side: u8) {
    match v {
        Value::Object(m) => {
            if m.is_empty() {
                return;
            }
            let idx = if hot { 0 } else { rng.below(m.len()) };
            let key = m.keys().nth(idx).unwrap().clone();
            edit_leaf(rng, m.get_mut(&key).unwrap(), hot, side);
        }
        Value::String(s) => {
            *s = if hot {
                format!("hot edit from rev{side}")
            } else {
                sentence(rng, 6)
            }
        }
        Value::Number(_) => {
            *v = if hot {
                json!(1000 + side as usize)
            } else {
                json!(rng.below(1000))
            }
        }
        Value::Bool(b) => *b = !*b,
        Value::Array(a) => a.push(if hot {
            json!(1_000_000 + side as usize)
        } else {
            json!(rng.below(1_000_000))
        }),
        Value::Null => {}
    }
}

fn mutate_collection(
    rng: &mut Rng,
    src: &Map<String, Value>,
    e: &Edits,
    side: u8,
    prefix: &str,
    mut make: impl FnMut(&mut Rng) -> Value,
) -> Map<String, Value> {
    let mut out = Map::new();

    for (key, val) in src {
        if rng.chance(e.delete) {
            continue;
        }
        let renamed = rng.chance(e.rename);
        let mut val = val.clone();

        if renamed {
            if e.edit_renamed {
                for _ in 0..2 {
                    edit_leaf(rng, &mut val, false, side);
                }
            }
        } else if rng.chance(e.modify) {
            let hot = rng.chance(e.contention);
            edit_leaf(rng, &mut val, hot, side);
        }

        let key = if renamed {
            format!("{key}-moved{side}")
        } else {
            key.clone()
        };
        out.insert(key, val);
    }

    let adds = (src.len() as f64 * e.add).round() as usize;
    for j in 0..adds {
        out.insert(format!("{prefix}-new{side}-{j:05}"), make(rng));
    }

    out
}

fn side_rng(seed: u64, side: u8) -> Rng {
    Rng::new(seed.wrapping_mul(31).wrapping_add(side as u64 + 1))
}

struct Scenario {
    merger: Merger,
    matchlist: MatchList,
    entries: u64,
}

impl Scenario {
    fn new(label: &str, base: Value, rev1: Value, rev2: Value) -> Self {
        let merger = Merger::new(base, rev1, rev2).expect("states must be JSON objects");
        let matchlist = merger.generate_matchlist();
        let conflicts = merger
            .merge_with_matchlist(matchlist.clone())
            .conflicts
            .len();
        announce(label, &matchlist, conflicts);
        let entries = matchlist.entries.len() as u64;
        Self {
            merger,
            matchlist,
            entries,
        }
    }

    fn docs(&self) -> (Value, Value, Value) {
        let s = &self.merger.state;
        (s.base.clone(), s.rev1.clone(), s.rev2.clone())
    }
}

fn announce(label: &str, ml: &MatchList, conflicts: usize) {
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap();
    if seen.iter().any(|l| l == label) {
        return;
    }
    seen.push(label.to_string());

    let (mut exact, mut renamed, mut unmatched) = (0usize, 0usize, 0usize);
    for e in &ml.entries {
        match e.kind {
            MatchKind::ExactKey => exact += 1,
            MatchKind::Renamed { .. } => renamed += 1,
            MatchKind::Unmatched => unmatched += 1,
        }
    }
    eprintln!(
        "[workload] {label:<36} entries={:<6} exact={exact:<6} renamed={renamed:<5} unmatched={unmatched:<5} conflicts={conflicts}",
        ml.entries.len()
    );
}

fn project_scenario(label: &str, shape: Shape, e: Edits, seed: u64) -> Scenario {
    let mut rng = Rng::new(seed);
    let base = project_doc(&mut rng, shape);

    let revise = |side: u8| -> Value {
        let mut rng = side_rng(seed, side);
        let mut doc = base.clone();
        let root = doc.as_object_mut().unwrap();

        if rng.chance(e.modify * 0.5) {
            root.insert("description".into(), json!(sentence(&mut rng, 9)));
        }

        let tasks = base["tasks"].as_object().unwrap();
        let mutated =
            mutate_collection(&mut rng, tasks, &e, side, "PROJ", |r| new_record(r, shape));
        root.insert("tasks".into(), Value::Object(mutated));
        doc
    };

    let (rev1, rev2) = (revise(1), revise(2));
    Scenario::new(label, base, rev1, rev2)
}

fn flat_scenario(label: &str, keys: usize, e: Edits, seed: u64) -> Scenario {
    let mut rng = Rng::new(seed);
    let base = flat_doc(&mut rng, keys);

    let revise = |side: u8| -> Value {
        let mut rng = side_rng(seed, side);
        let src = base.as_object().unwrap();
        Value::Object(mutate_collection(&mut rng, src, &e, side, "setting", |r| {
            scalar(r, 1)
        }))
    };

    let (rev1, rev2) = (revise(1), revise(2));
    Scenario::new(label, base, rev1, rev2)
}

fn edit_at_depth(rng: &mut Rng, v: &mut Value, depth: usize, side: u8) {
    if depth > 0 {
        if let Some(next) = v.get_mut("meta") {
            return edit_at_depth(rng, next, depth - 1, side);
        }
    }
    if let Value::Object(m) = v {
        let keys: Vec<String> = m
            .iter()
            .filter(|(_, x)| !x.is_object())
            .map(|(k, _)| k.clone())
            .collect();
        if !keys.is_empty() {
            let k = &keys[rng.below(keys.len())];
            edit_leaf(rng, m.get_mut(k).unwrap(), false, side);
        }
    }
}

fn chain_scenario(label: &str, depth: usize, edits_per_side: usize, seed: u64) -> Scenario {
    let mut rng = Rng::new(seed);
    let base = record(&mut rng, 4, depth, 0);

    let revise = |side: u8| -> Value {
        let mut rng = side_rng(seed, side);
        let mut doc = base.clone();
        for _ in 0..edits_per_side {
            let target = rng.below(depth + 1);
            edit_at_depth(&mut rng, &mut doc, target, side);
        }
        doc
    };

    let (rev1, rev2) = (revise(1), revise(2));
    Scenario::new(label, base, rev1, rev2)
}

fn tasks(records: usize) -> Shape {
    Shape {
        records,
        scalars: 5,
        depth: 1,
        array_len: 3,
    }
}

fn bench_matchlist(g: &mut BenchmarkGroup<'_, WallTime>, param: &str, s: &Scenario) {
    g.throughput(Throughput::Elements(s.entries));
    g.bench_function(BenchmarkId::new("matchlist", param), |b| {
        b.iter(|| black_box(&s.merger).generate_matchlist())
    });
}

fn bench_merge(g: &mut BenchmarkGroup<'_, WallTime>, param: &str, s: &Scenario) {
    g.throughput(Throughput::Elements(s.entries));
    g.bench_function(BenchmarkId::new("merge", param), |b| {
        b.iter_batched(
            || s.matchlist.clone(),
            |ml| black_box(&s.merger).merge_with_matchlist(ml),
            BatchSize::LargeInput,
        )
    });
}

fn bench_end_to_end(g: &mut BenchmarkGroup<'_, WallTime>, param: &str, s: &Scenario) {
    g.throughput(Throughput::Elements(s.entries));
    g.bench_function(BenchmarkId::new("end_to_end", param), |b| {
        b.iter_batched(
            || s.docs(),
            |(base, rev1, rev2)| {
                let mut m = Merger::new(base, rev1, rev2).unwrap();
                m.merge()
            },
            BatchSize::LargeInput,
        )
    });
}

fn bench_all(g: &mut BenchmarkGroup<'_, WallTime>, param: &str, s: &Scenario) {
    bench_matchlist(g, param, s);
    bench_merge(g, param, s);
    bench_end_to_end(g, param, s);
}

fn bench_scaling(c: &mut Criterion) {
    let mut g = c.benchmark_group("scaling");
    g.measurement_time(Duration::from_secs(6));
    for n in [10usize, 100, 1_000, 4_000] {
        let s = project_scenario(&format!("scaling/typical/n={n}"), tasks(n), TYPICAL, 1);
        bench_all(&mut g, &n.to_string(), &s);
    }
    g.finish();
}

fn bench_scenarios(c: &mut Criterion) {
    let mut g = c.benchmark_group("scenarios");

    let cases: [(&str, Edits); 7] = [
        ("identical", NONE),
        ("typical", TYPICAL),
        (
            "edit_heavy",
            Edits {
                modify: 0.5,
                contention: 0.2,
                ..NONE
            },
        ),
        (
            "conflict_storm",
            Edits {
                modify: 0.9,
                contention: 1.0,
                ..NONE
            },
        ),
        (
            "churn",
            Edits {
                add: 0.2,
                delete: 0.2,
                ..NONE
            },
        ),
        (
            "rename_heavy",
            Edits {
                rename: 0.2,
                ..NONE
            },
        ),
        (
            "rename_plus_edit",
            Edits {
                rename: 0.2,
                edit_renamed: true,
                ..NONE
            },
        ),
    ];

    for (name, edits) in cases {
        let s = project_scenario(&format!("scenarios/{name}"), tasks(500), edits, 2);
        bench_all(&mut g, name, &s);
    }
    g.finish();
}

fn bench_shapes(c: &mut Criterion) {
    let mut g = c.benchmark_group("shapes");

    let mut cases: Vec<(&str, Scenario)> = Vec::new();

    cases.push((
        "tasks",
        project_scenario("shapes/tasks", tasks(500), TYPICAL, 3),
    ));
    cases.push((
        "wide_shallow",
        project_scenario(
            "shapes/wide_shallow",
            Shape {
                records: 1_500,
                scalars: 3,
                depth: 0,
                array_len: 0,
            },
            TYPICAL,
            3,
        ),
    ));
    cases.push((
        "deep_records",
        project_scenario(
            "shapes/deep_records",
            Shape {
                records: 150,
                scalars: 4,
                depth: 12,
                array_len: 0,
            },
            TYPICAL,
            3,
        ),
    ));
    cases.push((
        "flat_config",
        flat_scenario("shapes/flat_config", 4_500, TYPICAL, 3),
    ));
    cases.push((
        "array_heavy_10pct_renamed",
        project_scenario(
            "shapes/array_heavy_10pct_renamed",
            Shape {
                records: 100,
                scalars: 3,
                depth: 0,
                array_len: 300,
            },
            Edits {
                rename: 0.1,
                ..TYPICAL
            },
            3,
        ),
    ));

    for (name, s) in &cases {
        bench_all(&mut g, name, s);
    }
    g.finish();
}

fn bench_depth(c: &mut Criterion) {
    let mut g = c.benchmark_group("depth");
    for depth in [8usize, 32, 120] {
        let s = chain_scenario(&format!("depth/chain/d={depth}"), depth, 10, 4);
        bench_all(&mut g, &depth.to_string(), &s);
    }
    g.finish();
}

fn bench_rename_ratio(c: &mut Criterion) {
    let mut g = c.benchmark_group("rename_ratio");
    g.sample_size(10);

    for pct in [0u32, 5, 10, 25, 50, 100] {
        let edits = Edits {
            rename: pct as f64 / 100.0,
            ..NONE
        };
        let s = project_scenario(&format!("rename_ratio/{pct}pct"), tasks(200), edits, 5);
        let param = format!("{pct}pct");
        bench_matchlist(&mut g, &param, &s);
        bench_end_to_end(&mut g, &param, &s);
    }
    g.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .sample_size(20)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3));
    targets = bench_scaling, bench_scenarios, bench_shapes, bench_depth, bench_rename_ratio
}
criterion_main!(benches);
