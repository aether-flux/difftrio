#![allow(unused)]

use serde_json::json;

use crate::matcher::State;

mod matcher;
mod types;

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
        },
    });
    let rev1 = json!({
        "txt": "Hello rev1",
        "obj2": json!({
            "more": 24,
        }),
        "arr1": json!([5, 7, 9]),
        "user": {
            "name": "B",
            "role": "dev",
        },
    });
    let rev2 = json!({
        "txt": "Hello rev2",
        "obj2": json!({
            "more": 25,
        }),
        "arr2": json!([5, 7, 9]),
        "user": {
            "name": "A",
            "role": "lead",
        },
    });

    let state = State::new(base, rev1, rev2)?;
    let matchlist = state.get_matchlist();

    println!("{:#?}", matchlist);

    Ok(())
}
