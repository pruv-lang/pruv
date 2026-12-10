import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [copy, fixture, ...outputs] = process.argv.slice(2);
// Lair dc75b4738: path, first line, last line, line count, sha256 prefix of the joined lines.
const ranges = [
  ["src/backend/requests/common.ts", 71, 71, 1, "183ae81f8d47c853"],
  ["src/backend/inputs/common.ts", 89, 94, 6, "3a1e3d12fa3a2542"],
  ["src/shared/schedules.ts", 11, 11, 1, "ad0ce4efc20c3787"],
  ["src/shared/task-actions.ts", 28, 37, 10, "addf497fb8c0a932"],
  ["src/backend/inputs/schedules.ts", 11, 206, 196, "f40331f0682e75e2"],
];
const pinned = ranges.flatMap(([path, first, last, count, digest]) => {
  const lines = readFileSync(resolve(copy, path), "utf8").split(/\r?\n/).slice(first - 1, last);
  assert.equal(lines.length, count, path);
  assert.equal(createHash("sha256").update(lines.join("\n")).digest("hex").slice(0, 16), digest, path + ":" + first);
  return lines;
});

const valibot = pathToFileURL(resolve(copy, "valibot/index.mjs")).href;
const moduleSource = [
  "import * as v from " + JSON.stringify(valibot) + ";",
  "class WireError extends Error { constructor(detail) { super(); this.detail = detail; } }",
  "const wire = (_key, detail) => detail;",
  "const describeReceived = () => '';",
  "const rejectInput = () => { throw new WireError({ index: 0 }); };",
  "const checkScheduleInput = value => { if (!value || typeof value !== 'object' || value.valid !== true) rejectInput(); return value; };",
  "const checkScheduleChat = value => value === true ? value : undefined;",
  pinned.join("\n"),
  "export { readTaskActionRequest, rejectImport, WireError };",
].join("\n");
const oracle = await import("data:text/javascript;base64," +
  Buffer.from(stripTypeScriptTypes(moduleSource)).toString("base64"));

const taskKinds = [
  "task-action-get", "task-action-set", "task-state-get", "task-state-detail-get",
  "task-dry-run", "task-dry-run-get", "task-run-retry", "task-resume",
  "task-handoff-show", "task-shot-get", "task-wait-answer", "task-export",
  "task-import", "task-webhook-info",
];
const actionNames = ["pause", "resume", "run", "delete", "seen"];
const numberFields = ["idleSeconds", "retryMax", "retryDelaySeconds", "aiDailyMax"];
const number = x => typeof x === "number" && !Number.isNaN(x);
const string = x => typeof x === "string";
const object = x => x !== null && typeof x === "object";
const flag = Number;
const state = (x, accepts) => x === undefined ? 0 : x === null ? 1 : accepts(x) ? 2 : 3;
const bytes = x => Buffer.from(string(x) ? x : "").toString("hex") || "-";
const field = x => [state(x, string), bytes(x)];
const present = (obj, name) => flag(Object.hasOwn(obj, name));
const retained = (obj, name) => !present(obj, name) ? 0 : obj[name] === null ? 1 : 2;
const list = x => Array.isArray(x) ? x : [];
// ScheduleArg: not an object, an object the schedule check rejects, an object it accepts.
const scheduleArg = x => !x || typeof x !== "object" || Array.isArray(x) ? 0 : x.valid === true ? 2 : 1;
// Offset: absent, not an integer, negative, zero or more.
const offset = x => x === undefined ? 0 : !Number.isInteger(x) ? 1 : x < 0 ? 2 : 3;
// Chats: absent, "delete", anything else.
const chats = x => x === undefined ? 0 : x === "delete" ? 1 : 2;

const chain = x => [state(x, object), ...["maxDepth", "maxPerRoot", "maxPerHour"].map(k => flag(number(x?.[k])))];
const settings = x => [
  state(x, object), ...field(x?.command), ...numberFields.map(k => state(x?.[k], number)),
  state(x?.deliver, object), ...field(x?.deliver?.sessionId), ...field(x?.deliver?.prefix), ...chain(x?.chain),
];
function settingsKeep(x) {
  if (x === null) return [1];
  const out = [2, ...["command", ...numberFields].map(k => present(x, k)), retained(x, "deliver")];
  if (x.deliver) out.push(present(x.deliver, "prefix"));
  out.push(retained(x, "chain"));
  return out;
}

function waitValues(x) {
  // These keys are omitted from the Valibot record traversal.
  const entries = object(x) ? Object.entries(x).filter(([k]) => !["__proto__", "constructor", "prototype"].includes(k)) : [];
  return [flag(object(x)), entries.length, ...entries.flatMap(([k, v]) => [...field(k), ...field(v)])];
}

function bundle(x) {
  const version = x?.version;
  const smallInteger = Number.isSafeInteger(version);
  return [flag(object(x)), bytes(x?.format), flag(smallInteger), smallInteger ? version : 0,
    ...field(x?.exportedAt), flag(Array.isArray(x?.tasks)), list(x?.tasks).length,
    ...list(x?.tasks).flatMap(item => {
      const a = item?.action;
      const needs = list(item?.needs);
      return [flag(object(item)), ...field(item?.ref), ...field(item?.name), flag(object(item?.definition)),
        state(a, object), ...field(a?.command), ...numberFields.map(k => flag(number(a?.[k]))),
        state(a?.deliver, object), ...field(a?.deliver?.prefix), ...chain(a?.chain),
        flag(Array.isArray(item?.needs)), needs.length,
        ...needs.flatMap(n => [flag(object(n)), ...field(n?.name), ...field(n?.label)])];
    })];
}
function bundleKeep(x) {
  return x.tasks.flatMap(({action}) => {
    if (!action) return [0];
    const out = [1, present(action, "deliver")];
    if (action.deliver) out.push(present(action.deliver, "prefix"));
    out.push(present(action, "chain"));
    return out;
  });
}

const scheduleWire = {
  "schedule-save": r => [...field(r.requestId), ...field(r.id), state(r.taskForm, x => x === true),
    state(r.command, string), scheduleArg(r.schedule)],
  "schedule-link": r => [...field(r.id), flag(r.chat === true)],
  "schedule-precheck-get": r => field(r.id),
  "schedule-local-log": r => [...field(r.id), offset(r.offset)],
  "schedule-action": r => [...field(r.id), bytes(r.action), ...field(r.requestId), ...field(r.eventKey), chats(r.chats)],
  "schedule-list": () => [],
  "schedule-finish": r => [...field(r.id), state(r.note, string)],
};
const taskWire = {
  "task-action-set": r => settings(r.settings),
  "task-dry-run-get": r => field(r.runId),
  "task-run-retry": r => field(r.eventId),
  "task-shot-get": r => field(r.name),
  "task-wait-answer": r => [...field(r.eventId), ...waitValues(r.values)],
  "task-export": r => [flag(Array.isArray(r.ids)), list(r.ids).length, ...list(r.ids).flatMap(field)],
  "task-import": r => bundle(r.bundle),
};

function expected(op, r) {
  try {
    if (op === "issue") {
      oracle.rejectImport({}, {path: r.map(key => ({key}))});
      assert.fail("rejectImport returned");
    }
    const read = Object.hasOwn(oracle.SCHEDULES_INPUTS, op) ? oracle.SCHEDULES_INPUTS[op] : oracle.readTaskActionRequest;
    const result = read(r);
    if (result === undefined) return [0, 0];
    const out = [1];
    switch (op) {
      case "schedule-save": return [...out, ...["id", "taskForm", "command"].map(k => present(result, k))];
      case "schedule-local-log": return [...out, present(result, "offset")];
      case "schedule-action": return [...out, actionNames.indexOf(result.action) + 1,
        present(result, "requestId"), present(result, "eventKey"), present(result, "chats")];
      case "schedule-finish": return [...out, present(result, "note")];
      case "task-action-set": return [...out, ...settingsKeep(result.settings)];
      case "task-run-retry": return [...out, present(result, "eventId")];
      case "task-import": return [...out, ...bundleKeep(result.bundle)];
      default: return out;
    }
  } catch (error) {
    if (!(error instanceof oracle.WireError)) throw error;
    return op === "issue" ? [error.detail.index] : [0, error.detail.index];
  }
}

function wire(op, r) {
  if (op === "issue") {
    const numeric = typeof r[2] === "number";
    return [op, flag(r[1] === "tasks"), flag(numeric), numeric ? r[2] : 0];
  }
  if (Object.hasOwn(scheduleWire, op)) return [op, ...scheduleWire[op](r)];
  const encode = Object.hasOwn(taskWire, r.kind) ? taskWire[r.kind] : () => [];
  return ["task", taskKinds.indexOf(r.kind) + 1, ...field(r.id), ...encode(r)];
}

const cases = JSON.parse(readFileSync(fixture, "utf8"));
if (outputs[0] === "--wire") {
  writeFileSync(outputs[1], cases.map(([op, r]) => wire(op, r).join(" ")).join("\n") + "\n");
} else {
  const want = cases.map(([op, r]) => expected(op, r));
  const reports = outputs.map(path => {
    const got = readFileSync(path, "utf8").trim().split("\n").map(line => JSON.parse(line));
    assert.equal(got.length, want.length, path);
    let differences = 0;
    const examples = [];
    for (let i = 0; i < want.length; i++) {
      if (JSON.stringify(got[i]) === JSON.stringify(want[i])) continue;
      differences++;
      if (examples.length < 5) examples.push({ index: i, op: cases[i][0], want: want[i], got: got[i] });
    }
    return { differences, examples };
  });
  console.log(JSON.stringify(reports));
}
