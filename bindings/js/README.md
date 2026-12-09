# difftrio

#### A library to perform three-way merge on JSON objects and reporting conflicts.

# About difftrio

For certain systems, there can come a need to manage different states and maintain a conflict-free merged state. For example, if two users make changes to the same state at the same time, it will result in two different states which may or may not contain conflicts. There needs to be a tool that performs this three-way merge between the base state and the changed states, as well as report on the conflicts, if any.
`difftrio` is a library that does exactly this. It performs a structural three-way merge between three states and returns a report specifying:

- `merged`: The merged state without conflicts
- `status`: true (no conflicts) / false (conflicts found)
- `conflicts`: A list of conflicts that were encountered while merging

## Working

For details on how `difftrio` works under the hood, refer to the root [`README.md`](../../README.md).

# Installation

Install the crate into your project:

```sh
npm install difftrio
```

# Usage

## Quick Example

```js
import { Difftrio } from "difftrio";

const base = {
  text: "Hello world",
  arr: [1, 2, 3],
};
const rev1 = {
  text: "Hello world",
  arr: [1, 2, 3],
  newval_1: {
    more: 24,
  },
};
const rev2 = {
  text: "Hello world",
  arr: [1, 2, 3],
  newval_2: 39,
};

const report = new Difftrio(base, rev1, rev2).merge();

console.log("Merge report:");
console.log("  success:", report.status);
console.log("  merged object:", report.merged);
console.log("  conflicts:", report.conflicts);
```

## Important Methods

### 1. new Difftrio()

The entry point, used to create a `Difftrio` object with the three states to be merged.

### 2. merge()

This method can be called on an existing `Difftrio` object. It creates a matchlist if one doesn't already exist, tries to merge the three states, and returns a merge report showing the status, merged state, and conflicts found.

# Tests and Benchmarks

Test results and benchmark data can be found at the root [`README.md`](../../README.md).

---

# License

MIT
