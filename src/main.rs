use std::io::{self, BufRead, Write};

use serde_json::{Map, Value, json};

use crate::merger::{Conflict, Merger};

mod matcher;
mod merger;

fn main() -> anyhow::Result<()> {
    let base = json!({
        "txt": "Hello base",
        "obj1": json!({
            "more": 24,
        }),
        "arr1": json!([5, 7, 9]),
        "user": {
            "name": "A",
            "role": "dev",
            "school": json!({
                "loc": "SF",
            }),
        },
        "v1": json!([1, 2, 3]),
    });
    let rev1 = json!({
        // "txt": "Hello rev1",
        "obj2": json!({
            "more": 24,
        }),
        "arr1": json!([5, 7, 9]),
        "user": {
            "name": "B",
            "role": "dev",
            "school": json!({
                "loc": "UK",
            }),
        },
        "v2": json!([1, 2, 3, 4]),
    });
    let rev2 = json!({
        // "txt": "Hello rev2",
        "obj2": json!({
            "more": 25,
        }),
        "arr2": json!([5, 7, 9]),
        "user": {
            "name": "A",
            "role": "lead",
            "school": json!({
                "loc": "IN",
            }),
        },
        "v1": json!([1, 2, 3]),
    });

    let mut merger = Merger::new(base, rev1, rev2)?;
    let mut report = merger.merge();

    if !report.status {
        resolve_conflicts_interactively(&mut report.merged, &report.conflicts);
    }

    println!(
        "\nFinal merged:\n{}",
        serde_json::to_string_pretty(&report.merged)?
    );

    Ok(())
}

fn prompt_line(reader: &mut impl BufRead, label: &str) -> io::Result<String> {
    print!("{label}");
    io::stdout().flush()?;
    let mut buf = String::new();
    reader.read_line(&mut buf)?;
    Ok(buf.trim().to_string())
}

fn default_path(c: &Conflict) -> String {
    if !c.rev2.0.is_empty() {
        c.rev2.0.clone()
    } else if !c.rev1.0.is_empty() {
        c.rev1.0.clone()
    } else {
        c.base.0.clone()
    }
}

fn set_at_path(root: &mut Value, dotted_path: &str, val: Value) -> anyhow::Result<()> {
    let Some(map) = root.as_object_mut() else {
        anyhow::bail!("merged root is not a JSON object");
    };
    let parts: Vec<&str> = dotted_path.split('.').filter(|s| !s.is_empty()).collect();
    let Some((leaf, parents)) = parts.split_last() else {
        anyhow::bail!("empty target key path");
    };

    let mut cur_map: &mut Map<String, Value> = map;
    for part in parents {
        let entry = cur_map
            .entry((*part).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        cur_map = entry.as_object_mut().expect("checked is_object");
    }

    cur_map.insert((*leaf).to_string(), val);
    Ok(())
}

fn delete_at_path(root: &mut Value, dotted_path: &str) -> bool {
    let Some(map) = root.as_object_mut() else {
        return false;
    };
    let parts: Vec<&str> = dotted_path.split('.').filter(|s| !s.is_empty()).collect();
    let Some((leaf, parents)) = parts.split_last() else {
        return false;
    };

    let mut cur_map: &mut Map<String, Value> = map;
    for part in parents {
        let Some(next) = cur_map.get_mut(*part).and_then(Value::as_object_mut) else {
            return false;
        };
        cur_map = next;
    }

    cur_map.remove(*leaf).is_some()
}

fn resolve_conflicts_interactively(merged: &mut Value, conflicts: &[Conflict]) {
    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());

    for (idx, conflict) in conflicts.iter().enumerate() {
        println!(
            "\n=== Conflict {}/{} : {} ===",
            idx + 1,
            conflicts.len(),
            conflict.name
        );
        println!(
            "  base ({:?}):  path={:?}, val={}",
            conflict.base_vs_rev1, conflict.base.0, conflict.base.1
        );
        println!(
            "  rev1 ({:?}):  path={:?}, val={}",
            conflict.base_vs_rev1, conflict.rev1.0, conflict.rev1.1
        );
        println!(
            "  rev2 ({:?}):  path={:?}, val={}",
            conflict.base_vs_rev2, conflict.rev2.0, conflict.rev2.1
        );
        println!("  [1] Use base   [2] Use rev1   [3] Use rev2   [4] Custom JSON   [d] Delete");

        let chosen_val: Option<Value> = loop {
            let choice = prompt_line(&mut reader, "Choice (1/2/3/4/d): ").unwrap_or_default();
            match choice.as_str() {
                "1" => break Some(conflict.base.1.clone()),
                "2" => break Some(conflict.rev1.1.clone()),
                "3" => break Some(conflict.rev2.1.clone()),
                "4" => {
                    let raw = prompt_line(&mut reader, "Enter JSON value: ").unwrap_or_default();
                    match serde_json::from_str::<Value>(&raw) {
                        Ok(v) => break Some(v),
                        Err(e) => println!("Invalid JSON ({e}), try again."),
                    }
                }
                "d" | "D" => break None,
                _ => println!("Pick 1, 2, 3, 4, or d."),
            }
        };

        let suggested = default_path(conflict);
        let path_input = prompt_line(
            &mut reader,
            &format!("Target key path [default: \"{suggested}\"]: "),
        )
        .unwrap_or_default();
        let target_path = if path_input.is_empty() {
            suggested
        } else {
            path_input
        };

        match chosen_val {
            Some(val) => {
                if let Err(e) = set_at_path(merged, &target_path, val) {
                    println!("Failed to set {target_path}: {e}");
                } else {
                    println!("Set \"{target_path}\".");
                }
            }
            None => {
                if delete_at_path(merged, &target_path) {
                    println!("Deleted \"{target_path}\".");
                } else {
                    println!("Key \"{target_path}\" was not present in merged.");
                }
            }
        }
    }
}
