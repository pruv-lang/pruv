// Oracle: real Valibot over the pinned Lair lines of the session-run input readers, cut from the --lair-copy tree
// by the ranges run.py writes (path, first, last, sha256 of the lines joined by "\n"). The host jobs are in encode().
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { isAbsolute } from "node:path/posix";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [copy, rangesFile, runner, lane, seed = "1", randomCount = "1000"] = process.argv.slice(2);
const sha = data => createHash("sha256").update(data).digest("hex");
assert.equal(sha(readFileSync(resolve(copy, "valibot/index.mjs"))),
  "cc7a8f7551082a19178f8e553e34fd23bea774113e3bcc4b914abc91f19a5cd0", "valibot/index.mjs");
const pinned = JSON.parse(readFileSync(rangesFile, "utf8")).flatMap(([file, first, last, digest]) => {
  const lines = readFileSync(resolve(copy, file), "utf8").split("\n").slice(first - 1, last);
  assert.equal(sha(lines.join("\n")), digest, file + ":" + first + "-" + last);
  return lines;
});
assert.equal(pinned.length, 194);
const valibot = pathToFileURL(resolve(copy, "valibot/index.mjs")).href;
const source = `
import * as v from ${JSON.stringify(valibot)};
import { isAbsolute } from "node:path/posix";
class WireError extends Error {
  constructor(detail, message) {
    super(message);
    this.detail = detail;
  }
}
const wire = (key, args) => ({ key, args });
` + pinned.join("\n") + "\nexport { WireError };";
const { SESSION_RUN_INPUTS: readers, WireError } = await import(
  "data:text/javascript;base64," + Buffer.from(stripTypeScriptTypes(source)).toString("base64")
);

const string = x => typeof x === "string";
const object = x => x !== null && typeof x === "object" && !Array.isArray(x);
const present = x => x !== undefined;
const hex = x => Buffer.from(string(x) ? x : "").toString("hex") || "-";
// 0 absent, 1 a string, 2 anything else.
const typed = x => [!present(x) ? 0 : string(x) ? 1 : 2, hex(x)];
const optional = x => [Number(string(x)), hex(x)];
const list = xs => [xs.length, ...xs.map(hex)];
const shape = x => !present(x) ? 0 : Array.isArray(x) ? 2 : 1;
const revision = x => !present(x) ? [0, 0] : Number.isSafeInteger(x) && x >= 0 ? [2, x + 0] : [1, 0];
const budget = x => !present(x) ? [0, 0, "-"] : Number.isSafeInteger(x) ? [1, x, "-"] : string(x) ? [2, 0, hex(x)] : [3, 0, "-"];
const flag = (x, literal) => !present(x) ? 0 : x === literal ? 1 : 2;
const uuid = n => "abcdef00-0000-0000-0000-" + n.toString(16).padStart(12, "0");
const id = uuid(0);
const upper = id.toUpperCase();
const request = uuid(1);
const turn = uuid(2);

function ids(x) {
  if (!Array.isArray(x)) return [];
  // One collision-free stand-in for undefined slots keeps Set equality and first positions.
  // Explicit undefined stays an invalid element because every visits it.
  const used = new Set(x);
  let index = 0;
  while (used.has(uuid(index))) index++;
  const hole = uuid(index);
  return Array.from({ length: x.length }, (_, i) => i in x ? x[i] : hole);
}
function attachments(x) {
  return [shape(x), ...list(ids(x))];
}
function answers(x) {
  if (!present(x)) return [0, 0];
  // A value that is not a string has no length: the host sends the whole field as the wrong shape.
  if (!object(x) || !Object.values(x).every(string)) return [1, 0];
  const entries = Object.entries(x);
  return [2, entries.length, ...entries.flatMap(([key, value]) => [key.length, value.length])];
}
function content(x) {
  if (!present(x)) return [0, 0, 0];
  if (!object(x)) return [1, 0, 0];
  const keys = Object.keys(x).length;
  return [2, keys, keys <= 50 ? JSON.stringify(x).length : 0];
}
function documents(x) {
  // every skips holes. The original sparse result is retained by the host.
  const paths = Array.isArray(x) ? Array.from({ length: x.length }, (_, i) => i in x ? x[i] : "/") : [];
  return [shape(x), paths.length, ...paths.flatMap(p => [hex(p), Number(string(p) && isAbsolute(p))])];
}

function encode(kind, r) {
  const session = hex(r.sessionId);
  const req = hex(r.requestId);
  const trn = hex(r.turnId);
  switch (kind) {
    case "send":
      return ["send", session, req, ...typed(r.mode), ...typed(r.planRevision), ...revision(r.draftRevision),
        ...typed(r.preparedRequestId), ...attachments(r.attachmentIds), ...budget(r.budgetSize),
        flag(r.omitMissingFolders, true), ...optional(r.text)];
    case "prepare-send":
      return [kind, session, req, ...revision(r.draftRevision), ...attachments(r.attachmentIds), ...optional(r.text)];
    case "request-receipt":
      return [kind, session, req, ...typed(r.expectedContentHash)];
    case "discard-prepared":
    case "dismiss-prepared":
      return ["request-ids", session, Number(Array.isArray(r.requestIds)),
        ...list(Array.isArray(r.requestIds) ? ids(r.requestIds) : [])];
    case "repeat-turn":
      return [kind, session, trn, req];
    case "respond-approval":
      return [kind, session, trn, hex(r.attemptId), hex(r.approvalId), ...typed(r.decision), ...typed(r.scope),
        ...content(r.content), ...answers(r.answers), flag(r.remember, true), flag(r.allowFor, "session"),
        flag(r.handoff, "agent"), flag(r.raiseToFull, true), ...typed(r.by), ...typed(r.byDevice), ...typed(r.byFrom)];
    case "list-prepared":
    case "stop":
    case "settings-topics-close":
      return ["session", session];
    case "resolve-unknown":
    case "recovery-now":
    case "recovery-cancel":
      return ["session-pair", session, trn];
    case "remove-attachment":
      return ["session-pair", session, hex(r.attachmentId)];
    case "summarize-handoff":
      return ["session-pair", session, req];
    case "continue-with-account":
      return [kind, session, trn, ...(r.account === null ? [3, "-"] : typed(r.account))];
    case "restart-session":
      return [kind, session, req, ...documents(r.documents), ...typed(r.afterTurnId), ...typed(r.askId),
        !present(r.sendNext) ? 0 : r.sendNext === false ? 1 : r.sendNext === true ? 2 : 3];
    case "compact":
      return [kind, session, req, ...revision(r.draftRevision)];
    case "terminal-signal":
      return [kind, session, ...typed(r.signal)];
    case "send-cancel":
      return [kind, session, trn, ...typed(r.steerId)];
    case "settings-topic-start":
      return [kind, session, req, hex(r.topic), ...optional(r.text)];
    default:
      throw new Error("Unexpected reader " + kind);
  }
}

const wire = [];
const expected = [];
const labels = [];
const known = {};
const common = {
  sessionId: id, requestId: request, turnId: turn, attemptId: uuid(3), approvalId: uuid(4),
  text: "x", attachmentId: uuid(5), requestIds: [request, id, request, upper],
  decision: "accept", account: null, documents: ["/path"], signal: "done", topic: "sample",
};

function caseFor(kind, patch = {}, label = "valid defaults", spec) {
  const r = { ...common, kind, ...patch };
  let oracleResult;
  try {
    oracleResult = readers[kind](r);
  } catch (error) {
    if (!(error instanceof WireError)) throw error;
    assert.deepEqual(error.detail, { key: "wireWork.request.restartDocLimit", args: { limit: 120 } });
    oracleResult = 2;
  }
  let reply = oracleResult === 2 ? "2" : oracleResult === undefined ? "0" : "1";
  if (reply === "1" && (kind === "discard-prepared" || kind === "dismiss-prepared")) {
    const values = Array.from(r.requestIds);
    reply += " " + oracleResult.requestIds.map(x => values.indexOf(x)).join(" ");
  }
  if (spec !== undefined) assert.equal(reply, spec, kind + " / " + label);
  wire.push(encode(kind, r).join(" "));
  expected.push(reply);
  labels.push(kind + " / " + label);
}

const fields = {
  send: {
    sessionId: [id, upper, 1, null, id.slice(1), id + "0", id + "\n", id.replace("-", "0")],
    requestId: [request, 0, null], mode: ["research", "plan", "execute", "", true],
    planRevision: [id, upper, null, 0, "x"], draftRevision: [-1, 0, 1, -0, 1.5, NaN, Infinity,
      Number.MAX_SAFE_INTEGER - 1, Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER + 1, "1", null],
    preparedRequestId: [request, request.toUpperCase(), id, null, true],
    attachmentIds: [[], [id], [id, id], [id, upper], [null], [undefined], {}, "x",
      new Array(1), new Array(2), [id, , uuid(1)], ...[15, 16, 17].map(n => Array.from({ length: n }, (_, i) => uuid(i)))],
    budgetSize: [1, 2, 4, 8, "unlimited", 0, 3, "1", null],
    omitMissingFolders: [true, false, 1, null], text: ["", " ", "ok", null, 1],
  },
  "request-receipt": {
    expectedContentHash: ["a".repeat(63), "a".repeat(64), "a".repeat(65), "Af".repeat(32),
      "g".repeat(64), "a".repeat(64) + "\n", null, 1],
  },
  "discard-prepared": {
    requestIds: [[], [id], [id, upper, id], [true], [undefined], {}, new Array(1), [id, , upper, , id],
      ...[99, 100, 101].map(n => Array.from({ length: n }, (_, i) => uuid(i % 10)))],
  },
  "respond-approval": {
    turnId: [turn, null], attemptId: [uuid(3), null], approvalId: [uuid(4), null],
    decision: ["accept", "decline", "cancel", "bad", null],
    scope: ["once", "project", "project-all", "bad", null],
    content: [{}, [], null, true, ...[49, 50, 51].map(n => Object.fromEntries(Array.from({ length: n }, (_, i) => [i, 0])))],
    answers: [{}, [], null, true, { a: null }, { a: 1 }, { "": "" },
      ...[3, 4, 5].map(n => Object.fromEntries(Array.from({ length: n }, (_, i) => [i, ""])))],
    remember: [true, false, null], allowFor: ["session", "bad", null],
    handoff: ["agent", "bad", null], raiseToFull: [true, false, null],
    by: ["", "x", 1, null], byDevice: [id, upper, "bad", null], byFrom: ["local", "device", "bad", null],
  },
  "continue-with-account": {
    account: [null, "acc_" + "a".repeat(15), "acc_" + "a".repeat(16), "acc_" + "a".repeat(17),
      "acc_" + "A".repeat(16), "ACC_" + "0".repeat(16), "default", 1],
  },
  "restart-session": {
    documents: [[], ["/"], ["/a\0"], ["relative"], ["C:\\a"], [null], [undefined], new Array(2),
      {}, ...[119, 120, 121].map(n => Array(n).fill("/"))],
    afterTurnId: [id, upper, "bad", false], askId: [id, upper, "bad", null],
    sendNext: [true, false, "false", null],
  },
  "terminal-signal": { signal: ["input", "done", "asking", "bad", null] },
  "send-cancel": { steerId: [id, upper, "bad", null] },
  "settings-topic-start": {
    topic: ["", "a", "a9-", "a".repeat(39), "a".repeat(40), "a".repeat(41), "a\n", "A", "9a", "é", "a_b", 1],
    text: ["", " ", "x", null],
  },
};

function select(names, x) {
  return Object.fromEntries(names.map(name => [name, x[name]]));
}
fields["prepare-send"] = select(["draftRevision", "attachmentIds", "text"], fields.send);
fields.compact = select(["draftRevision"], fields.send);
fields["dismiss-prepared"] = fields["discard-prepared"];
assert.deepEqual(readers["retry-save"]({ kind: "retry-save", opaque: true }), { kind: "retry-save", opaque: true });
assert.deepEqual(readers["list-prepared-all"]({ opaque: true }), { kind: "list-prepared-all" });

const kinds = Object.keys(readers).filter(k => !["retry-save", "list-prepared-all"].includes(k));
for (const kind of kinds) {
  caseFor(kind, {}, "valid defaults", ["discard-prepared", "dismiss-prepared"].includes(kind) ? "1 0 1 3" : "1");
  caseFor(kind, { sessionId: undefined }, "missing session", "0");
  for (const [field, values] of Object.entries(fields[kind] ?? {})) {
    [undefined, ...values].forEach((value, i) => caseFor(kind, { [field]: value }, field + "/" + i));
  }
}

for (const name of ["allowFor", "scope", "remember", "handoff", "answers", "content"]) {
  caseFor("respond-approval", { raiseToFull: true, [name]: fields["respond-approval"][name][0] }, "raise conflicts with " + name, "0");
}
caseFor("respond-approval", { decision: "decline", raiseToFull: true }, "raise with decline", "0");
caseFor("respond-approval", { by: "", byDevice: id, byFrom: "device", raiseToFull: true }, "raise allows attribution", "1");
caseFor("restart-session", { sessionId: false, documents: new Array(121) }, "document limit precedes session", "2");
caseFor("send", { text: "", attachmentIds: new Array(1) }, "single sparse attachment", "1");
caseFor("send", { text: "x", attachmentIds: new Array(2) }, "duplicate holes", "0");
caseFor("dismiss-prepared", { requestIds: [id, , id, , upper] }, "sparse dedupe", "1 0 1 4");
caseFor("restart-session", { documents: new Array(120) }, "sparse documents at cap", "1");

const space = [9, 10, 11, 12, 13, 32, 0xa0, 0x1680, ...Array.from({ length: 11 }, (_, i) => 0x2000 + i),
  0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff];
for (const cp of space) {
  const text = String.fromCodePoint(cp);
  for (const kind of ["send", "prepare-send", "settings-topic-start"]) {
    caseFor(kind, { text }, "trim U+" + cp.toString(16), "0");
    caseFor(kind, { text: text + "x" }, "non-space after U+" + cp.toString(16), "1");
  }
  caseFor("send", { text, attachmentIds: [id] }, "space with attachment U+" + cp.toString(16), "1");
}
for (const cp of [0, 8, 14, 0x85, 0x180e, 0x200b, 0xd800, 0xdc00]) {
  caseFor("send", { text: String.fromCodePoint(cp) }, "non-trim U+" + cp.toString(16), "1");
}
for (const char of ["x", "é", "한", "😀"]) {
  const fill = n => char.repeat(Math.floor(n / char.length)) + "x".repeat(n % char.length);
  for (const delta of [-1, 0, 1]) {
    const wanted = delta <= 0 ? "1" : "0";
    for (const kind of ["send", "prepare-send", "settings-topic-start"]) {
      caseFor(kind, { text: fill(50000 + delta) }, "text cap " + char + "/" + delta, wanted);
    }
    caseFor("restart-session", { documents: ["/" + fill(4095 + delta)] }, "file cap " + char + "/" + delta, wanted);
    caseFor("respond-approval", { by: fill(80 + delta) }, "by cap " + char + "/" + delta, wanted);
    caseFor("respond-approval", { answers: { [fill(2000 + delta)]: "" } }, "answer key cap " + char + "/" + delta, wanted);
    caseFor("respond-approval", { answers: { a: fill(4000 + delta) } }, "answer value cap " + char + "/" + delta, wanted);
    caseFor("respond-approval", { content: { a: fill(262136 + delta) } }, "content cap " + char + "/" + delta, wanted);
  }
}

// JSON serialization failures cannot be represented as length codes.
const cycle = {};
cycle.self = cycle;
const unencodable = [[cycle, TypeError], [{ a: 1n }, TypeError], [{ toJSON: () => undefined }, TypeError],
  [{ toJSON() { throw new RangeError("hook"); } }, RangeError]];
for (const [value, error] of unencodable) {
  assert.throws(() => readers["respond-approval"]({ ...common, content: value }), error);
  assert.equal(readers["respond-approval"]({ ...common, sessionId: 1, content: value }), undefined);
}
known["non-wire content serialization throws"] = unencodable.length;

// Fixed cases: the boundaries of every reader, the oracle decides each answer.
const generated = wire.length;
const textKinds = ["send", "prepare-send", "settings-topic-start"];
for (let cp = 0; cp < 32; cp++) {
  for (const kind of textKinds) caseFor(kind, { text: String.fromCharCode(cp) }, "control " + cp);
}
for (const text of ["", ...space.map(cp => String.fromCodePoint(cp)), space.map(cp => String.fromCodePoint(cp)).join("")]) {
  for (const kind of textKinds) {
    caseFor(kind, { text }, "blank without attachment " + hex(text));
    caseFor(kind, { text, attachmentIds: [id] }, "blank with attachment " + hex(text));
  }
}
for (const char of ["x", "é", "前", "😀"]) {
  for (const n of [50000, 50001]) {
    const text = char.repeat(Math.floor(n / char.length)) + "x".repeat(n % char.length);
    for (const kind of textKinds) caseFor(kind, { text }, "units " + char + " " + n);
  }
}
for (const bad of [id.slice(1), id, id + "0", upper, id.replace("a", "g")]) {
  for (const kind of kinds) caseFor(kind, { sessionId: bad }, "session id " + bad);
  caseFor("send", { planRevision: bad }, "plan id " + bad);
  caseFor("send-cancel", { steerId: bad }, "steer id " + bad);
}
const many = n => Array.from({ length: n }, (_, i) => uuid(i));
for (const attachmentIds of [[], [id], many(16), many(17), [id, id], new Array(1), [id, , upper], {}, null]) {
  caseFor("send", { attachmentIds }, "attachments " + JSON.stringify(attachmentIds));
  caseFor("prepare-send", { attachmentIds }, "attachments " + JSON.stringify(attachmentIds));
}
for (const requestIds of [[], [id], many(100), many(101), [id, id], [upper, id, upper, id], [id, 1]]) {
  caseFor("discard-prepared", { requestIds }, "request ids " + requestIds.length);
  caseFor("dismiss-prepared", { requestIds }, "request ids " + requestIds.length);
}
for (const documents of [[], ["/a"], Array(120).fill("/a"), Array(121).fill("/a"), ["a/b"], [""], [1], ["/a", null],
  ["/" + "x".repeat(4095)], ["/" + "x".repeat(4096)], "/a", null]) {
  caseFor("restart-session", { documents }, "documents " + JSON.stringify(documents).slice(0, 40));
}
const picks = [
  ["send", "mode", ["research", "plan", "execute", "Research", "", 1]],
  ["respond-approval", "decision", ["accept", "decline", "cancel", "Accept", "", 1]],
  ["respond-approval", "scope", ["once", "project", "project-all", "Once", "", 1]],
  ["send", "budgetSize", [1, 2, 4, 8, "unlimited", 3, 0, -1, 1.5, 16, "Unlimited", "1", "", true]],
  ["terminal-signal", "signal", ["input", "done", "asking", "Done", "", 1]],
  ["respond-approval", "byFrom", ["local", "device", "Local", "", 1]],
];
for (const [kind, field, values] of picks) {
  for (const value of values) caseFor(kind, { [field]: value }, field + " " + JSON.stringify(value));
}
for (const name of ["allowFor", "scope", "remember", "handoff", "answers", "content", "decision", "by", "byDevice", "byFrom"]) {
  for (const value of [undefined, ...fields["respond-approval"][name]]) {
    caseFor("respond-approval", { raiseToFull: true, [name]: value }, "raise with " + name + " " + JSON.stringify(value));
  }
}
for (const account of [null, undefined, "acc_" + "0".repeat(16), "acc_" + "A".repeat(16), "acc_" + "a".repeat(15),
  "acc_" + "a".repeat(17), "abc_" + "a".repeat(16), 3]) {
  caseFor("continue-with-account", { account }, "account " + account);
}
for (const topic of ["a", "a".repeat(40), "a".repeat(41), "1a", "A", "Ab", "aB", "a-1", "-a", "", undefined]) {
  caseFor("settings-topic-start", { topic }, "topic " + topic);
}
const answerSets = [{}, ...[1, 4, 5].map(n => Object.fromEntries(Array.from({ length: n }, (_, i) => ["k" + i, "v"]))),
  { ["k".repeat(2000)]: "" }, { ["k".repeat(2001)]: "" }, { a: "v".repeat(4000) }, { a: "v".repeat(4001) },
  { a: "v", b: 1 }, { a: null }, [], "x", null];
for (const answers of answerSets) caseFor("respond-approval", { answers }, "answers " + JSON.stringify(answers).slice(0, 40));
for (const by of ["x".repeat(80), "x".repeat(81), "é".repeat(80), "é".repeat(81), "😀".repeat(40), "😀".repeat(40) + "x"]) {
  caseFor("respond-approval", { by }, "by " + by.length);
}
const fixed = wire.length - generated;

let state = BigInt.asUintN(32, BigInt(seed));
function next(n) {
  state = (1664525n * state + 1013904223n) & 0xffffffffn;
  return Number((state >> 8n) % BigInt(n));
}
for (let i = 0; i < Number(randomCount); i++) {
  const kind = kinds[next(kinds.length)];
  const choices = { sessionId: [id, upper, "", undefined, false], ...fields[kind] };
  const names = Object.keys(choices);
  const patch = {};
  for (let j = next(4); j > 0; j--) {
    const name = names[next(names.length)];
    const values = choices[name];
    patch[name] = values[next(values.length + 1)];
  }
  caseFor(kind, patch, "random " + i);
}

if (runner === "--oracle-only") {
  console.log(JSON.stringify({ cases: wire.length, fixed, known }));
} else {
  const input = join(dirname(resolve(rangesFile)), "wire.txt");
  writeFileSync(input, wire.join("\n") + "\n");
  const result = spawnSync(runner, [lane, input], { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 });
  if (result.error) throw result.error;
  assert.equal(result.status, 0, result.stderr);
  const actual = result.stdout.trimEnd().split("\n");
  assert.equal(actual.length, expected.length);
  let differences = 0;
  let first = null;
  for (let i = 0; i < expected.length; i++) {
    if (actual[i] === expected[i]) continue;
    differences++;
    first ??= { label: labels[i], expected: expected[i], actual: actual[i] };
  }
  console.log(JSON.stringify({ cases: expected.length, fixed, differences, known, first }));
}
