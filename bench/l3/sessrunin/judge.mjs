import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { isAbsolute } from "node:path/posix";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [copy, runner, seed = "1", randomCount = "1000"] = process.argv.slice(2);
const ranges = {
  "src/backend/requests/common.ts": [[71,71]],
  "src/shared/contracts.ts": [[132,132]],
  "src/shared/schedule-lists.ts": [[27,27],[35,35]],
  "src/shared/session-run.ts": [[7,7]],
  "src/backend/accounts.ts": [[10,10],[13,13]],
  "src/backend/inputs/common.ts": [[28,28],[33,33],[39,39],[42,42],[89,91],[94,94],[96,96],[105,105]],
  "src/backend/inputs/session-run.ts": [[17,17],[19,89],[91,195]],
};
const digests = {
  "src/backend/requests/common.ts": "087ed24574e6e90557854ef9f787ff1b265e870adafcf084cde008727621e888",
  "src/shared/contracts.ts": "096b1b8c5b1ceef46eb0b7fbe9b944801bdd2d32e869163c454a631bedbc87ea",
  "src/shared/schedule-lists.ts": "1f66cced9945e2129639db4b29095a2b66d5a55e70d94e77057f02e7c6a14874",
  "src/shared/session-run.ts": "e8e982eda4eabe3b2d8f01847e929f7af4c0f3a30b64a55bf7ee29aedce8de20",
  "src/backend/accounts.ts": "2f6e8a90948e2d1581e284b8bb55b1389b23e9eead8509327975d88fdd35a051",
  "src/backend/inputs/common.ts": "2390318a7ed20ae4f9e4ecb9eae120d7f83ec3a155c09a2ccbd10cfc8c4d073f",
  "src/backend/inputs/session-run.ts": "3407e57b2381e80bb12ff2c0d5c7bf4c1c5a92f44a3c04de77a0692e6cf92cb0",
  "valibot/index.mjs": "cc7a8f7551082a19178f8e553e34fd23bea774113e3bcc4b914abc91f19a5cd0",
};
const pinned = readFileSync(new URL("./lair-lines.ts", import.meta.url), "utf8").trimEnd().split("\n");
let offset = 0;
for (const [file, digest] of Object.entries(digests)) {
  const data = readFileSync(resolve(copy, file));
  assert.equal(createHash("sha256").update(data).digest("hex"), digest, file);
  if (!ranges[file]) continue;
  const lines = data.toString("utf8").split("\n");
  for (const [start, end] of ranges[file]) {
    for (let line = start; line <= end; line++) {
      assert.equal(pinned[offset++], lines[line - 1], file + ":" + line);
    }
  }
}
assert.equal(offset, pinned.length);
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
const type = x => x === undefined ? 0 : string(x) ? 1 : 2;
const typed = x => [type(x), hex(x)];
const list = xs => [xs.length, ...xs.map(hex)];
const nums = xs => [xs.length, ...xs];
const pick = (x, choices) => !present(x) ? 0 : choices.includes(x) ? choices.indexOf(x) + 1 : -1;
const revision = x => [Number(present(x)), Number(Number.isSafeInteger(x)), Number.isSafeInteger(x) ? x : 0];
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
  return [Array.isArray(x) ? 1 : present(x) ? 2 : 0, ...list(ids(x))];
}
function answers(x) {
  const entries = object(x) ? Object.entries(x) : [];
  return [!present(x) ? 0 : object(x) ? 1 : 2,
    ...nums(entries.map(([key]) => key.length)),
    ...nums(entries.map(([, value]) => string(value) ? value.length : -1))];
}
function content(x) {
  const keys = object(x) ? Object.keys(x).length : 0;
  return [!present(x) ? 0 : object(x) ? 1 : 2, keys,
    object(x) && keys <= 50 ? JSON.stringify(x).length : 0];
}
function documents(x) {
  // every skips holes. The original sparse result is retained by the host.
  const paths = Array.isArray(x) ? Array.from({ length: x.length }, (_, i) => i in x ? x[i] : "/") : [];
  return [Number(Array.isArray(x)), ...list(paths),
    ...nums(paths.map(p => string(p) ? isAbsolute(p) ? 2 : 1 : 0))];
}

function encode(kind, r) {
  const session = hex(r.sessionId);
  const req = hex(r.requestId);
  const trn = hex(r.turnId);
  const text = [Number(string(r.text)), hex(r.text)];
  switch (kind) {
    case "send":
      return ["send_verdict", session, req, pick(r.mode, ["research", "plan", "execute"]),
        ...typed(r.planRevision), ...revision(r.draftRevision), ...typed(r.preparedRequestId),
        ...attachments(r.attachmentIds), pick(r.budgetSize, [1, 2, 4, 8, "unlimited"]),
        pick(r.omitMissingFolders, [true]), ...text];
    case "prepare-send":
      return ["prepare_send_verdict", session, req, ...revision(r.draftRevision), ...attachments(r.attachmentIds), ...text];
    case "request-receipt":
      return ["request_receipt_verdict", session, req, ...typed(r.expectedContentHash)];
    case "discard-prepared":
    case "dismiss-prepared":
      return ["request_ids_verdict", session, Number(Array.isArray(r.requestIds)), ...list(ids(r.requestIds))];
    case "repeat-turn":
      return ["repeat_turn_verdict", session, trn, req];
    case "respond-approval":
      return ["respond_approval_verdict", session, trn, hex(r.attemptId), hex(r.approvalId),
        pick(r.decision, ["accept", "decline", "cancel"]), pick(r.scope, ["once", "project", "project-all"]),
        ...content(r.content), ...answers(r.answers), pick(r.remember, [true]), pick(r.allowFor, ["session"]),
        pick(r.handoff, ["agent"]), pick(r.raiseToFull, [true]), ...typed(r.by), ...typed(r.byDevice),
        pick(r.byFrom, ["local", "device"])];
    case "list-prepared":
    case "stop":
    case "settings-topics-close":
      return ["session_verdict", session];
    case "resolve-unknown":
    case "recovery-now":
    case "recovery-cancel":
      return ["session_pair_verdict", session, trn];
    case "remove-attachment":
      return ["session_pair_verdict", session, hex(r.attachmentId)];
    case "summarize-handoff":
      return ["session_pair_verdict", session, req];
    case "continue-with-account":
      return ["continue_with_account_verdict", session, trn, r.account === null ? 3 : type(r.account), hex(r.account)];
    case "restart-session":
      return ["restart_session_verdict", session, req, ...documents(r.documents),
        ...typed(r.afterTurnId), ...typed(r.askId), pick(r.sendNext, [false, true])];
    case "compact":
      return ["compact_verdict", session, req, ...revision(r.draftRevision)];
    case "terminal-signal":
      return ["terminal_signal_verdict", session, pick(r.signal, ["input", "done", "asking"])];
    case "send-cancel":
      return ["send_cancel_verdict", session, trn, ...typed(r.steerId)];
    case "settings-topic-start":
      return ["settings_topic_start_verdict", session, req, hex(r.topic), ...text];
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
  console.log(JSON.stringify({ cases: wire.length, known }));
} else {
  const result = spawnSync(runner, [], {
    input: wire.join("\n") + "\n", encoding: "utf8", maxBuffer: 16 * 1024 * 1024,
  });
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
  console.log(JSON.stringify({ cases: expected.length, differences, known, first }));
}
