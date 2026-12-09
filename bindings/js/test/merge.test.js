import test from "node:test";
import assert from "node:assert/strict";
import { Difftrio } from "../dist/index.js";

test("clean three-way merge applies non-overlapping changes", () => {
  const base = { title: "Draft", count: 1 };
  const rev1 = { title: "Final", count: 1 };
  const rev2 = { title: "Draft", count: 2 };

  const result = new Difftrio(base, rev1, rev2).merge();

  assert.equal(result.status, true);
  assert.equal(result.conflicts.length, 0);
  assert.deepEqual(result.merged, { title: "Final", count: 2 });
});

test("conflicting edits report status false and populate conflicts", () => {
  const base = { status: "open" };
  const rev1 = { status: "in_progress" };
  const rev2 = { status: "closed" };

  const result = new Difftrio(base, rev1, rev2).merge();

  assert.equal(result.status, false);
  assert.ok(result.conflicts.length >= 1);
});
