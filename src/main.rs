#![allow(unused)]

use serde_json::json;

use crate::diff::State;

mod diff;
mod types;

fn main() -> anyhow::Result<()> {
    let base = json!({
        "txt": "Hello base",
        "obj1": json!({
            "more": 24,
        }),
        "arr1": json!([5, 7, 9]),
    });
    let rev1 = json!({
        "txt": "Hello rev1",
        "obj2": json!({
            "more": 24,
        }),
        "arr1": json!([5, 7, 9]),
    });
    let rev2 = json!({
        "txt": "Hello rev2",
        "obj2": json!({
            "more": 25,
        }),
        "arr2": json!([5, 7, 9]),
    });

    let state = State::new(base, rev1, rev2)?;
    let matchlist = state.get_matchlist();

    println!("{:#?}", matchlist);

    Ok(())
}
