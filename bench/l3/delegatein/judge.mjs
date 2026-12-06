import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [copy, fixture, ...outputs] = process.argv.slice(2);
const ranges = [
  [
    "src/backend/requests/common.ts",
    71,
    71
  ],
  [
    "src/backend/inputs/common.ts",
    42,
    42
  ],
  [
    "src/backend/inputs/common.ts",
    89,
    94
  ],
  [
    "src/backend/inputs/common.ts",
    119,
    119
  ],
  [
    "src/shared/role-policy.ts",
    9,
    9
  ],
  [
    "src/backend/inputs/delegation.ts",
    9,
    94
  ]
];
const pinned = readFileSync(new URL("./lair-lines.ts", import.meta.url), "utf8").trimEnd().split("\n");
let line = 0;
for (const [path, first, last] of ranges) {
  const source = readFileSync(resolve(copy, path), "utf8").split(/\r?\n/);
  for (let n = first; n <= last; n++) assert.equal(pinned[line++], source[n - 1], path + ":" + n);
}
assert.equal(line, pinned.length);

const valibot = pathToFileURL(resolve(copy, "valibot/index.mjs")).href;
const source = [
  "import * as v from " + JSON.stringify(valibot) + ";",
  "class ShapeError extends Error {}",
  "class WireError extends Error {}",
  "const rejectInput = () => { throw new ShapeError(); };",
  "let calls;",
  "const context = { textLanguageOf() { calls.push('language'); }, engineEnabled() { calls.push('engines'); } };",
  `const parseDelegateTarget = target => {
    calls.push('target');
    if (target === 1) return { target: {} };
    if (target === 2) return { error: 'target' };
    if (target === 3) return { error: 'target', errorI18n: {} };
    return {};
  };`,
  pinned.join("\n"),
  "export { delegationApprovalSchema, delegateDirectSchema, changeApplySchema, ShapeError, WireError };",
  "export const lengthFits = (s, n) => fits(v.pipe(v.string(), v.maxLength(n)), s);",
  `export function invoke(kind, input) {
    calls = [];
    try {
      return { value: Object.hasOwn(DELEGATION_INPUTS, kind) ? DELEGATION_INPUTS[kind](input, context) : undefined, calls };
    } catch (error) {
      return { error, calls };
    }
  }`,
].join("\n");
const oracle = await import("data:text/javascript;base64," +
  Buffer.from(stripTypeScriptTypes(source)).toString("base64"));

const kinds = ["stop-delegation", "delegation-approval", "delegation-retry", "delegation-release",
  "delegate-direct", "delegation-view", "delegation-change", "delegation-steer-text"];
const actions = ["apply", "undo", "discard", "cancel-schedule", "schedule-apply"];
const decisions = ["accept", "decline"];
const roles = ["research", "design", "implement", "verify", "review", "chores", "debate", "docs", "translate"];
const optional = ["role", "mode", "folder", "continue", "timeoutMinutes"];
const id = "abcdef00-1234-abcd-5678-0123456789ab";
const direct = { sessionId: id, clientRequestId: id, task: "" };
const approval = { sessionId: id, delegationId: id, approvalId: id, decision: "accept" };
const apply = { sessionId: id, delegationId: id, attemptId: id, action: "apply", version: "v" };
const bytes = x => (typeof x === "string" ? Buffer.from(x).toString("hex") : "") || "-";
const state = (x, type) => x === undefined ? 0 : x === null ? 1 : typeof x === type ? 2 : 3;
const skip = x => x === undefined ? 0 : x === true ? 1 : x === false ? 2 : 3;

function encode(op, x) {
  if (op === "utf16") return [op, bytes(x[0]), x[1]];
  if (op === "id-byte") return [op, ...x];
  if (op === "digit" || op === "lower-hex") return [op, x];
  if (op === "optional") return [op, state(x, "string"), Number(x === "" || typeof x !== "string")];
  if (op === "keep") return [op, state(x, "string")];
  if (op === "skip" || op === "apply-code") return [op, skip(x)];
  if (["id", "task", "folder", "version", "decision", "role", "action"].includes(op)) return [op, bytes(x)];
  const kind = kinds.indexOf(x.kind) + 1;
  const s = bytes(x.sessionId), d = bytes(x.delegationId), a = bytes(x.attemptId);
  switch (kind) {
    case 1: case 3: case 4: return [kind, s, d];
    case 2: return [kind, s, d, bytes(x.approvalId), bytes(x.decision)];
    case 5: return [kind, s, bytes(x.clientRequestId), Number(typeof x.task === "string"), bytes(x.task),
      state(x.role, "string"), bytes(x.role), state(x.mode, "string"), state(x.folder, "string"), bytes(x.folder),
      state(x.continue, "string"), state(x.timeoutMinutes, "number"), x.target ?? 0];
    case 6: return [kind, s, d, bytes(x.action), a, skip(x.skipConflicts)];
    case 7: return [kind, s, d, bytes(x.action), a, bytes(x.version), skip(x.skipConflicts)];
    case 8: return [kind, s, bytes(x.turnId), bytes(x.steerId)];
    default: return [0];
  }
}

function expected(op, x) {
  const { fits, idSchema, delegationApprovalSchema, delegateDirectSchema, changeApplySchema } = oracle;
  switch (op) {
    case "id": return fits(idSchema, x);
    case "id-byte": return fits(idSchema, id.slice(0, x[0]) + String.fromCharCode(x[1]) + id.slice(x[0] + 1));
    // Intersect the source identifier's accepted alphabet with the helper's input class.
    case "digit": return x < 65 && fits(idSchema, String.fromCharCode(x) + id.slice(1));
    case "lower-hex": return (x < 65 || x >= 97) && fits(idSchema, String.fromCharCode(x) + id.slice(1));
    case "utf16": return oracle.lengthFits(...x);
    case "task": return fits(delegateDirectSchema, { ...direct, task: x });
    case "folder": return fits(delegateDirectSchema, { ...direct, folder: x });
    case "version": return fits(changeApplySchema, { ...apply, version: x });
    case "decision": return fits(delegationApprovalSchema, { ...approval, decision: x }) ? decisions.indexOf(x) + 1 : 0;
    case "role": return fits(delegateDirectSchema, { ...direct, role: x }) ? roles.indexOf(x) + 1 : 0;
    case "action": return oracle.invoke("delegation-change", { ...apply, action: x }).value ? actions.indexOf(x) + 1 : 0;
    case "optional": {
      const folder = typeof x === "string" && x !== "" ? "a".repeat(4097) : x;
      return fits(delegateDirectSchema, { ...direct, folder });
    }
    case "keep": {
      const { value } = oracle.invoke("delegate-direct", { ...direct, mode: x });
      return Number(Object.hasOwn(value, "mode"));
    }
    case "skip": return fits(changeApplySchema, { ...apply, skipConflicts: x });
    case "apply-code": {
      const { value } = oracle.invoke("delegation-view", { ...apply, skipConflicts: x });
      return Object.hasOwn(value, "skipConflicts") ? 2 : 1;
    }
  }
  const { value, error, calls } = oracle.invoke(x.kind, x);
  if (x.kind === "delegate-direct") {
    if (error instanceof oracle.ShapeError) {
      assert.deepEqual(calls, []);
      return 1;
    }
    assert.deepEqual(calls, ["language", "engines", "target"]);
    if (error instanceof oracle.WireError) return 3;
    if (error?.constructor === Error) return 2;
    if (error) throw error;
    return 10 + 32 * Number(Object.hasOwn(value, "target")) +
      optional.reduce((mask, key, bit) => mask + 2 ** bit * Number(Object.hasOwn(value, key)), 0);
  }
  if (error) throw error;
  if (!value) return 0;
  if (value.kind === "delegation-approval") return decisions.indexOf(value.decision) + 1;
  if (value.kind === "delegation-view" || value.kind === "delegation-change") {
    if (value.action === "apply") return Object.hasOwn(value, "skipConflicts") ? 2 : 1;
    return actions.indexOf(value.action) + 2;
  }
  return 1;
}

const cases = JSON.parse(readFileSync(fixture, "utf8"));
if (outputs[0] === "--wire") {
  writeFileSync(outputs[1], cases.map(([op, x]) => encode(op, x).join(" ")).join("\n") + "\n");
} else {
  const wanted = cases.map(([op, x]) => expected(op, x));
  const reports = outputs.map(path => {
    const got = readFileSync(path, "utf8").trim().split("\n").map(JSON.parse);
    assert.equal(got.length, wanted.length, path);
    let differences = 0;
    const examples = [];
    got.forEach((actual, i) => {
      if (actual === wanted[i]) return;
      differences++;
      if (examples.length < 6) examples.push({ case: i, input: JSON.stringify(cases[i]).slice(0, 250), expected: wanted[i], actual });
    });
    return { differences, examples };
  });
  console.log(JSON.stringify(reports));
}
