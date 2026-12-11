# difftrio

[![crates.io](https://img.shields.io/crates/v/difftrio?style=for-the-badge)](https://crates.io/crates/difftrio)
[![npm](https://img.shields.io/npm/v/difftrio?style=for-the-badge)](https://npmjs.com/package/difftrio)

#### A library to perform three-way merge on JSON objects and reporting conflicts.

# About difftrio

For certain systems, there can come a need to manage different states and maintain a conflict-free merged state. For example, if two users make changes to the same state at the same time, it will result in two different states which may or may not contain conflicts. There needs to be a tool that performs this three-way merge between the base state and the changed states, as well as report on the conflicts, if any.
`difftrio` is a library that does exactly this. It performs a structural three-way merge between three states and returns a report specifying:

- `merged`: The merged state without conflicts
- `status`: true (no conflicts) / false (conflicts found)
- `conflicts`: A list of conflicts that were encountered while merging

## Working

`difftrio` works in two major phases:

### 1. MatchList

The three states may have multiple changes that correspond to each other. At times, the change can rename the key itself, meaning regular key-based matching isn't guranteed to work. So, there needs a way to prepare a list that can contain keys from each state that correspond to each other.
This is where `MatchList` comes. Its a struct which contains a vector of `MatchEntry`s:

```rust
pub struct MatchEntry {
    pub base_path: Option<String>,
    pub rev1_path: Option<String>,
    pub rev2_path: Option<String>,
    pub kind: MatchKind,
}
pub enum MatchKind {
    ExactKey,
    Renamed { similarity: u16 },
    Unmatched,
}
```

`MatchKind` is an enum describing the relationship between the keys. The algorithm runs in its three mini-phases:

1. Exact keys in `base` are matched with each other in the first phase.
2. Leftover keys are matched based on their similarity scores, which above a certain threshold (currently 0.75 or 75%) are matched as `Renamed`.
3. In the final phase, the remaining keys are matched as `Unmatched` and will be treated as keys that are newly added (if not in `base`) or deleted (if only in `base`).

#### Similarity

The similarity matching between two values is done with the jaccard similarity rule. For two arrays `a` and `b`:

```
jaccard_similarity = len(intersection(a, b))/len(union(a, b))
```

For two objects, I flatten the objects into arrays of `(String, Value)` and perform jaccard similarity on the flattened array.

### 2. Merge

This step generates the matchlist internally, and uses it to try and merge the three states into one. Here's the algorithm:

1. Create an empty vector of Conflicts and an initially empty `merged` Value.
2. For every `entry` in MatchList entries:

- Break down the key paths from dotted notation into their actual values in their respective states.
- Compare the values in `base` to the values in `rev1` and `rev2` and classify the changes as `Unchanged/Modified/Deleted/Added`.
- Different combinations of these two changes result in a different action:
  - (Unchanged, Unchanged): Base wins
  - (Modified, Unchanged) / (Unchanged, Modified): Modified wins
  - (Modified, Modified) / (Added, Added): If both modified/added values are equal then merge with new value, otherwise conflict
  - (Added, Unchanged) / (Unchanged, Added): Added value wins
  - (Deleted, Unchanged) / (Unchanged, Deleted): Conflict
  - (Deleted, Modified) / (Modified, Deleted): Conflict
  - (Deleted, Deleted): Deleted from final merged state
- If the merge was successful, add the final value to the `merged` Value at the correct key.
- If the merge was unsuccessful, add the returned conflict to the list of conflicts.

3. Create a merge report:

- status: true if conflict list is empty, false otherwise
- merged: value of merged state so far (excluding conflicted values)
- conflicts: list of conflicts that were encountered

4. Return

# Installation

Install the crate into your project:

```sh
cargo add difftrio
```

# Usage

## Quick Example

```rust
use difftrio::Merger;
use serde_json::json;

fn main() {
  let base = json!({
      "text": "Hello world",
      "arr": json!([1, 2, 3]),
  });
  let rev1 = json!({
      "text": "Hello world",
      "arr": json!([1, 2, 3]),
      "newval_1": json!({
          "more": 24,
      }),
  });
  let rev2 = json!({
      "text": "Hello world",
      "arr": json!([1, 2, 3]),
      "newval_2": 39,
  });

  let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
  let report = merger.merge();

  println!("Merge report:\n{:#?}", report);
}
```

## Important Methods

### 1. Merger::new()

The entry point, used to create a `Merger` object with the three states to be merged. It returns a Result, which can be `?`ed if the caller function returns `Result<_, Box<dyn std::error::Error>>`.

### 2. merge()

This method can be called on an existing `Merger` object. It creates a matchlist if one doesn't already exist, tries to merge the three states, and returns a merge report showing the status, merged state, and conflicts found.

### 3. merge_with_matchlist()

This is another method to be called on a `Merger` object, but it explicitly requires the user to pass an existing matchlist as an argument.

### 4. generate_matchlist()

This method on `Merger` generates a matchlist and returns it.

### 5. set_matchlist()

This method on `Merger` takes a matchlist as argument and sets it as the `Merger`'s matchlist.

### 6. generate_and_set_matchlist()

This method on `Merger` generates a matchlist and sets it as the `Merger`'s matchlist.

# Tests and Benchmarks

`difftrio` currently passes all tests written in the `tests/` directory. To run tests yourself:

```sh
cargo test
```

Similarly, to run the criterion benchmarks:

```sh
cargo bench
```

## Benchmarks

| Category     | Case           | Param | matchlist (µs) | merge (µs) | end_to_end (µs) | Match Share (%) | Throughput (items/s) | Conclusion                                                                                                                                                                   |
| ------------ | -------------- | ----- | -------------- | ---------- | --------------- | --------------- | -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Scaling      | scaling        | 10    | 87.525         | 98.143     | 261.75          | 33.43839542     | 67051.39266          | Balanced matchlist and merge costs                                                                                                                                           |
| Scaling      | scaling        | 100   | 1109.4         | 1147.4     | 2896.8          | 38.29743165     | 58211.73549          | Scales roughly 11x end-to-end for 10x input, matchlist at ~38.3% of total runtime                                                                                            |
| Scaling      | scaling        | 1000  | 2019.5         | 13611      | 46504           | 4.342637192     | 48282.35521          | end-to-end and merge shoot up, while matchlist stays unusually low                                                                                                           |
| Scaling      | scaling        | 4000  | 266560         | 61781      | 354970          | 75.09366989     | 17561.54957          | Matchlist takes ~75.1% of runtime, proving candidate matching being the biggest bottleneck                                                                                   |
| Rename Ratio | rename ratio   | 0     | 2275.2         |            | 6441.4          | 35.32151396     | 532875               | All keys match at exact same name                                                                                                                                            |
| Rename Ratio | rename ratio   | 10    | 4177.5         |            | 8222.5          | 50.80571602     | 2419.354839          | Low rename rate nearly doubles matchlist time                                                                                                                                |
| Rename Ratio | rename ratio   | 50    | 51712          |            | 56195           | 92.02242192     | 1390.085907          | Half-renamed keys spike matchlist to ~92% of runtime                                                                                                                         |
| Rename Ratio | rename ratio   | 100   | 177320         |            | 187640          | 94.50010659     | 822.0078913          | Worst case rename load pushes matchlist to 94.5%                                                                                                                             |
| Scenarios    | identical      | 100   | 5955.2         | 6552.1     | 16334           | 36.45892004     | 10401.75027          | Fastest scenario end-to-end, with matchlist and merge nearly even as unchanged entries pass through quickly                                                                  |
| Scenarios    | typical        | 100   | 7615.1         | 6710.7     | 19941           | 38.18815506     | 8754.829748          | Highest end-to-end time in the three scenarios                                                                                                                               |
| Scenarios    | conflict_storm | 100   | 5762.7         | 6912.5     | 17877           | 32.23527437     | 9819.260151          | merge slightly higher than 'identical' and 'typical', due to constructing and collecting Conflict records with cloned values                                                 |
| Depth        | depth          | 8     | 17.349         | 34.929     | 71.983          | 24.10152397     | 193141.8546          | Very fast                                                                                                                                                                    |
| Depth        | depth          | 32    | 79.083         | 248.05     | 483.68          | 16.35027291     | 118399.6803          | end-to-end rises ~6.7x for 4x depth, with merge growing faster than matchlist                                                                                                |
| Depth        | depth          | 120   | 333.58         | 4666.4     | 5272.2          | 6.327149956     | 35046.11485          | merge accounts for majority of the time while matchlist is only ~6.3%, showing that deep path traversal and state merging scale more steeply with depth than matching itself |

---

# License

MIT
