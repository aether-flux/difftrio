use serde_json::json;

use crate::merger::Merger;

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
    let report = merger.merge();

    println!("{}", report.status);
    println!("{}", report.merged);
    println!("{:#?}", report.conflicts);

    Ok(())
}
