import {
  JsMerger,
  type JsConflict,
  type JsDiffState,
  type JsSideState,
} from "../index.js";

export type { JsConflict, JsDiffState, JsSideState };

export type JsonValue =
  string | number | boolean | null | JsonValue[] | { [key: string]: JsonValue };

export interface MergeOutput {
  status: boolean;
  merged: JsonValue;
  conflicts: JsConflict[];
}

export class Difftrio {
  private native: JsMerger;

  constructor(base: JsonValue, rev1: JsonValue, rev2: JsonValue) {
    this.native = new JsMerger(base, rev1, rev2);
  }

  merge(): MergeOutput {
    return this.native.merge() as MergeOutput;
  }
}
