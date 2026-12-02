use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use difftrio::Merger;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy)]
enum Scenario {
    CleanSync,
    RenameHeavy,
    ConflictHeavy,
}

impl Scenario {
    fn label(self) -> &'static str {
        match self {
            Self::CleanSync => "clean_sync",
            Self::RenameHeavy => "rename_heavy",
            Self::ConflictHeavy => "conflict_heavy",
        }
    }
}

fn build_fixture(task_count: usize, depth: usize, scenario: Scenario) -> (Value, Value, Value) {
    let mut base_tasks = Map::new();
    let mut rev1_tasks = Map::new();
    let mut rev2_tasks = Map::new();

    for i in 0..task_count {
        let base_id = format!("PROJ-{i}");
        let mut base_item = json!({
            "title": format!("Task {i} title"),
            "description": format!("Detailed description for task {i} in project-as-code workflow"),
            "due": format!("2026-12-{:02}", (i % 28) + 1),
            "priority": if i % 3 == 0 { "HIGH" } else { "MEDIUM" },
            "status": "INCOMPLETE",
            "tags": ["cli", "sync", format!("sprint-{}", i % 5)],
        });

        // Add optional nested depth to stress recursive object descent
        if depth > 0 {
            let mut nested = json!({ "value": i, "owner": "team-a" });
            for d in 1..depth {
                nested = json!({ format!("layer_{d}"): nested });
            }
            base_item["meta"] = nested;
        }

        let mut r1_item = base_item.clone();
        let mut r2_item = base_item.clone();

        match scenario {
            Scenario::CleanSync => {
                if i % 2 == 0 {
                    r1_item["status"] = json!("IN_PROGRESS");
                }
                if i % 3 == 0 {
                    r2_item["priority"] = json!("URGENT");
                }
                base_tasks.insert(base_id.clone(), base_item);
                rev1_tasks.insert(base_id.clone(), r1_item);
                rev2_tasks.insert(base_id, r2_item);
            }
            Scenario::RenameHeavy => {
                let r1_key = if i % 2 == 0 {
                    format!("PROJ-{i}-REV1")
                } else {
                    base_id.clone()
                };
                let r2_key = if i % 3 == 0 {
                    format!("PROJ-{i}-REV2")
                } else {
                    base_id.clone()
                };
                if i % 4 == 0 {
                    r1_item["status"] = json!("IN_PROGRESS");
                }
                base_tasks.insert(base_id, base_item);
                rev1_tasks.insert(r1_key, r1_item);
                rev2_tasks.insert(r2_key, r2_item);
            }
            Scenario::ConflictHeavy => {
                if i % 2 == 0 {
                    r1_item["status"] = json!("IN_PROGRESS");
                    r2_item["status"] = json!("COMPLETE");
                }
                if i % 5 == 0 {
                    r1_item["due"] = json!("2026-12-25");
                }
                base_tasks.insert(base_id.clone(), base_item);
                rev1_tasks.insert(base_id.clone(), r1_item);
                rev2_tasks.insert(base_id, r2_item);
            }
        }
    }

    let make_doc = |tasks: Map<String, Value>| {
        json!({
            "project": "PROJ",
            "description": "Benchmark fixture for three-way structured merge",
            "tasks": Value::Object(tasks),
        })
    };

    (
        make_doc(base_tasks),
        make_doc(rev1_tasks),
        make_doc(rev2_tasks),
    )
}

fn bench_scenarios_and_scale(c: &mut Criterion) {
    let scenarios = [
        Scenario::CleanSync,
        Scenario::RenameHeavy,
        Scenario::ConflictHeavy,
    ];
    let sizes = [10usize, 100, 500];

    for scenario in scenarios {
        let mut group = c.benchmark_group(format!("merge/{}", scenario.label()));

        for &n in &sizes {
            group.throughput(Throughput::Elements(n as u64));
            let (base, rev1, rev2) = build_fixture(n, 2, scenario);
            let mut merger =
                Merger::new(base, rev1, rev2).expect("failed to create Merger state object");

            group.bench_with_input(BenchmarkId::new("matchlist", n), &n, |b, _| {
                b.iter(|| {
                    merger.generate_and_set_matchlist();
                    black_box(&merger.matchlist);
                });
            });

            // Populate matchlist once before benchmarking the merge phase
            merger.generate_and_set_matchlist();
            let cached_list = merger.matchlist.clone();

            group.bench_with_input(BenchmarkId::new("apply_merge", n), &n, |b, _| {
                b.iter(|| {
                    let report = merger.merge_with_matchlist(black_box(cached_list.clone()));
                    black_box(report);
                });
            });
        }

        group.finish();
    }
}

fn bench_nesting_depth(c: &mut Criterion) {
    let mut group = c.benchmark_group("merge/nesting_depth");
    let depths = [0usize, 2, 5, 10];

    for &d in &depths {
        let (base, rev1, rev2) = build_fixture(100, d, Scenario::CleanSync);
        let merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");

        group.bench_with_input(
            BenchmarkId::new("full_cold_merge_100_tasks", d),
            &d,
            |b, _| {
                b.iter(|| {
                    let mut m = merger.clone();
                    let report = m.merge();
                    black_box(report);
                });
            },
        );
    }

    group.finish();
}

criterion_group!(benches, bench_scenarios_and_scale, bench_nesting_depth);
criterion_main!(benches);
