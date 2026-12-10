import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {stripTypeScriptTypes} from "node:module";
import {join} from "node:path";

// Lair dc75b4738. Each judged range is pinned by line numbers and sha256; the text is read from the pinned file.
const paths = {
  downloads: "src/desktop/browser/downloads.ts",
  library: "src/renderer/browser-library.ts",
  shared: "src/shared/preview-tab.ts",
};
const RANGES = [
  ["downloads", 14, 19, "8906fb73b8c5e8aa15b18a863daba96ba055a4a9b361006624daf9aad712404a"],
  ["downloads", 55, 56, "76218ca72c428533c56e55f3d98a10ea33b9fdb3b1247c840d06db64ec6e7683"],
  ["downloads", 67, 82, "174564ed9e882b0b1ac92309134f937f6dc56ffb405f9c5ebd1c2fb5ace7e934"],
  ["downloads", 160, 180, "4adec24bbe3f706f72c97b97a10360920b7fc9ca19952a758e877d53857fb390"],
  ["downloads", 182, 182, "1e0081d4ce07d52b49e2546b1f111101b2193fc31caeb0f1375a18660d978eca"],
  ["downloads", 185, 207, "f4ee289da1e1f3f046606b763a17dacb4e4994d89d863fc7e6ab5d0cdc1c86b1"],
  ["downloads", 217, 233, "9042c7941d5921509856de1eac33d0f36c179024b7c6b0913edada18bfb90c92"],
  ["downloads", 279, 321, "25428b1b1e9d88c349d7738f7402454c407b10adb464b76e3d81886df8fd4e91"],
  ["library", 84, 93, "b045aaafef8d0eb97bb3da11e2171a0f49766d054ceb31f5f5fec55a5284320c"],
  ["library", 254, 254, "044e506348f0193a96045ea96907017d77572c7f10a0b60df14302b72853cced"],
  ["library", 259, 270, "8ec42ed8e78c121d41c312bfd225f7897cc050e9269e50ac88d81695e25edefc"],
  ["library", 336, 336, "2af49d6f0f172dcda0e71c317dc20c3f65fb12fb185a8c6dc285bfb77f28c5a5"],
  ["library", 338, 343, "e00da13ecbc412f5879083f03f35da50e046e960b216533b570ba8d329836355"],
  ["library", 345, 354, "87261bdb27e146b049fef89a9ef4c8857b7f9f0d357134abde4bb8485a4cd218"],
  ["shared", 268, 268, "8206b0f4a4bc753158ffc1c976001a1a657191d1c3feddb615b0dbed361848f4"],
  ["shared", 279, 279, "de87b191b2e6e96b0196ae468eae676cf6824b471e0ce7fd8211e3f47de33f2e"],
];

const [copy, seed = "1", count = "100"] = process.argv.slice(2);
assert(copy, "usage: node judge.mjs <lair-copy> [seed] [count]");
assert(Number.isSafeInteger(Number(seed)), "seed must be an integer");
assert(Number.isSafeInteger(Number(count)) && Number(count) >= 0, "count must be nonnegative");

const files = new Map(Object.entries(paths).map(([name, path]) =>
  [name, readFileSync(join(copy, path), "utf8").split("\n")]));
const pinned = new Map();
for (const [file, first, last, digest] of RANGES) {
  const text = files.get(file).slice(first - 1, last).join("\n");
  assert.equal(createHash("sha256").update(text).digest("hex"), digest, paths[file] + ":" + first + "-" + last);
  pinned.set(file + ":" + first, text);
}
const downloads = line => pinned.get("downloads:" + line);
const library = line => pinned.get("library:" + line);
const shared = line => pinned.get("shared:" + line);

function compile(source, args = []) {
  const body = source.replace(/^export /gm, "");
  const wrapped = "(function(" + args.join(",") + ") {\n" + body + "\n})";
  return Function("return " + stripTypeScriptTypes(wrapped))();
}

const core = compile([
  shared(268), shared(279), downloads(14), downloads(55), downloads(67), downloads(182),
  "return { PREVIEW_DOWNLOAD_STATES, PREVIEW_DOWNLOAD_ACTIONS, VERSION, SAVE_MS, SCOPE_LIMIT,",
  "TOTAL_LIMIT, URL_LIMIT, isState, isCount, readEntry, totalOf };",
].join("\n"))();
const states = core.PREVIEW_DOWNLOAD_STATES;
const actions = core.PREVIEW_DOWNLOAD_ACTIONS;
const renderer = compile([
  library(84), library(254), library(259), library(336), library(338), library(345),
  "return { downloadActionAllowed, rowButtons, finished, bytesText, stateText };",
].join("\n"), ["PREVIEW_DOWNLOAD_ACTIONS", "webLibrary", "webReceive", "t"]);
const render = (web = false, receive = false) => renderer(actions, () => web, () => receive,
  (key, args) => key === "browser.panel.bytes" ? String(args.n) : {key, n: args?.n});
const desktop = render();
const scopeOracle = compile(downloads(160) + "\nenforceLimits(scope);",
  ["scopes", "drop", "scope", "SCOPE_LIMIT", "TOTAL_LIMIT"]);
const refreshOracle = compile(downloads(185) + "\nrefresh(record);",
  ["record", "totalOf", "now", "scheduleSave", "notifyEntry", "deps"]);
const finishOracle = compile(downloads(217) + "\nfinish(record, state);",
  ["record", "state", "detach", "live", "now", "totalOf", "scheduleSave", "notifyEntry", "enforceLimits"]);
const controlOracle = compile([
  "let disposed = disposedInitially;",
  "const access = async () => {",
  "  if (!fileOk) throw new Error('missing file');",
  "  disposed = disposedAfter;",
  "};",
  "return ({", downloads(279), "}).control(scope, id, action);",
].join("\n"), ["scope", "id", "action", "disposedInitially", "disposedAfter", "fileOk",
  "load", "scopes", "drop", "find", "live", "deps", "refresh"]);

const cases = [];
const encode = value => typeof value === "boolean" ? Number(value) :
  typeof value === "number" && !Number.isFinite(value) ? String(value) : value;
const encodeInput = value => Object.is(value, -0) ? "-0" : encode(value);
function add(op, input, expected, kd = null, spec = expected) {
  cases.push({
    op,
    input: [op, ...input.map(encodeInput)].join("\t"),
    expected: expected.map(encode),
    kd,
    spec: spec.map(encode),
  });
}

let random = Number(seed) >>> 0;
function rand(size) {
  random = (Math.imul(random, 1664525) + 1013904223) >>> 0;
  return Math.floor(random * size / 2 ** 32);
}
const flag = () => rand(2) === 1;
const pick = values => values[rand(values.length)];
const hex = text => Buffer.from(text).toString("hex") || "-";
const unknown = "unknown";
const asState = code => states[code] ?? unknown;
const asAction = code => actions[code] ?? unknown;
const bit = (mask, index) => !!(mask & (1 << index));
const inTable = (table, code) => code >= 0 && code < table.length;
let hostSide = 0;

add("constants", [], [core.VERSION, core.SAVE_MS, core.SCOPE_LIMIT, core.TOTAL_LIMIT, core.URL_LIMIT]);
for (const code of [-1, 0, 1, 2, 3, 4, 5, 6, 100]) {
  add("is_state", [code], [core.isState(asState(code))]);
}
function countCase(value) {
  // NumberKind: 0 not a number, 1 non-finite, 2 negative, 3 count.
  const kind = typeof value !== "number" ? 0 : !Number.isFinite(value) ? 1 : value < 0 ? 2 : 3;
  add("is_count", [kind], [core.isCount(value)]);
}
const counts = [undefined, null, "0", {}, NaN, Infinity, -Infinity, -1, -.25, -0, 0, .25, 1, Number.MAX_SAFE_INTEGER];
for (const value of counts) countCase(value);

const optional = ["origin", "url", "path", "total", "endedAt", "sessionId", "tabId"];
function readCase(row) {
  const isString = field => typeof row?.[field] === "string";
  const state = states.indexOf(row?.state);
  const input = [state, isString("id"), isString("name"), core.isCount(row?.received),
    core.isCount(row?.startedAt), isString("origin"), isString("url"), hex(isString("url") ? row.url : ""),
    isString("path"), core.isCount(row?.total), core.isCount(row?.endedAt), isString("sessionId"), isString("tabId")];
  const result = core.readEntry(row);
  if (!result) {
    add("read_entry", input, [-1]);
    return;
  }
  assert.equal(result.origin, isString("origin") ? row.origin : "");
  assert.equal(result.live, false);
  assert.equal(result.canResume, false);
  const mask = optional.reduce((mask, field, index) =>
    mask | ((field === "origin" ? isString("origin") : Object.hasOwn(result, field)) ? 1 << index : 0), 0);
  add("read_entry", input, [states.indexOf(result.state) + 8 * mask]);
}
const baseRow = {id: "", name: "download", state: "progress", received: 0, startedAt: 1, live: true, canResume: true};
const optionalValues = ["https://example.test", "https://example.test/한글", "\t\0", 0, .5, "", "tab"];
for (const state of states) {
  for (let mask = 0; mask < 128; mask++) {
    const row = {...baseRow, state};
    optional.forEach((field, i) => { if (bit(mask, i)) row[field] = optionalValues[i]; });
    readCase(row);
  }
}
for (const value of [null, 0, "", true, [], {}, {...baseRow, state: unknown}]) readCase(value);
readCase({...baseRow, origin: "", url: ""});
for (const field of ["id", "name", "state", "received", "startedAt", ...optional]) {
  for (const value of counts) readCase({...baseRow, [field]: value});
}
for (const n of [core.URL_LIMIT - 1, core.URL_LIMIT, core.URL_LIMIT + 1]) {
  readCase({...baseRow, url: "a".repeat(n)});
  readCase({...baseRow, url: "한".repeat(n)});
  readCase({...baseRow, url: "😀".repeat(Math.floor(n / 2)) + "a".repeat(n % 2)});
}

function limitsCase(rows, target, perScope = core.SCOPE_LIMIT, totalMax = core.TOTAL_LIMIT, timeKey = time => time) {
  const scopes = new Map();
  const encoded = [];
  let idCount = 0;
  const ids = new Map();
  rows.forEach(([scope, id, live, startedAt], index) => {
    if (!scopes.has(scope)) {
      scopes.set(scope, {entries: []});
      ids.set(scope, new Map());
    }
    scopes.get(scope).entries.push({id, live, startedAt, index});
    const scopeIds = ids.get(scope);
    if (!scopeIds.has(id)) scopeIds.set(id, idCount++);
    encoded.push(scope, scopeIds.get(id), live, timeKey(startedAt));
  });
  assert.deepEqual([...scopes].flatMap(([, value]) => value.entries.map(entry => entry.index)),
    rows.map((_, index) => index), "limits input must be grouped by scope insertion order");
  const removed = [];
  const drop = (scope, ids) => {
    const record = scopes.get(scope);
    if (!record || ids.size === 0) return;
    for (const entry of record.entries) if (ids.has(entry.id)) removed.push(entry.index);
    record.entries = record.entries.filter(entry => !ids.has(entry.id));
    if (record.entries.length === 0) scopes.delete(scope);
  };
  scopeOracle(scopes, drop, target, perScope, totalMax);
  add("enforce_limits", [target, perScope, totalMax, rows.length, ...encoded], removed);
}
const makeRows = (n, scopes, live, time) => Array.from({length: n}, (_, i) =>
  [Math.floor(i * scopes / n), i, live(i), time(i)]);
for (const n of [0, 99, 100, 101, 1999, 2000, 2001, 2100]) {
  const scopes = n < 102 ? 1 : 30;
  limitsCase(makeRows(n, scopes, i => i % 11 === 0, i => i % 17), 0);
}
limitsCase(makeRows(2100, 30, () => true, i => i), 0);
limitsCase(makeRows(2100, 30, i => i > 20, i => i), 99);
limitsCase([[3, 0, true, 6], [3, 1, false, 8], [3, 0, false, 9], [1, 0, false, 0]], 3, 1, 1);
limitsCase([[4, 1, false, 2], [4, 0, false, 1], [2, 1, false, 1], [2, 0, false, 3]], 99, 5, 1);
limitsCase([[2, 1, false, 5], [2, 2, false, 1], [0, 3, false, 0]], 2, 1, 1);
limitsCase([[2, 7, false, 5], [2, 7, true, 10], [0, 7, false, 4]], 2, 0, 1);

// The host can preserve nonnegative fractional timestamps by encoding the entire column as ordered bit keys.
const timestamp = new DataView(new ArrayBuffer(8));
function timestampKey(time) {
  assert(core.isCount(time));
  timestamp.setFloat64(0, time === 0 ? 0 : time);
  return timestamp.getBigInt64(0).toString();
}
limitsCase([
  [3, 0, false, 1.25], [3, 1, false, 0], [3, 2, false, 1.24],
  [1, 3, false, 1.24], [1, 4, false, -0], [2, 5, true, .5],
], 99, 5, 3, timestampKey);

function totalCase(bytes) {
  add("total_of", [bytes], [core.totalOf({getTotalBytes: () => bytes}) ?? -1]);
}
for (const bytes of [-1, 0, 1, 1023, 1024, 1048576, Number.MAX_SAFE_INTEGER]) totalCase(bytes);

function refreshCase(oldState, interrupted, paused, oldResume, newResume, moved, due) {
  const entry = {state: asState(oldState), canResume: oldResume, received: 7, total: 9};
  const item = {
    getState: () => interrupted ? "interrupted" : "progressing",
    isPaused: () => paused,
    canResume: () => newResume,
    getReceivedBytes: () => moved ? 8 : 7,
    getTotalBytes: () => 0,
  };
  const calls = [];
  const record = {entry, item, scope: "scope", lastSentAt: 10, onState: () => calls.push("state")};
  refreshOracle(record, core.totalOf, () => due ? 20 : 19, () => calls.push("save"),
    () => calls.push("notify"), {progressMs: 10});
  assert.equal(entry.total, undefined);
  const newState = states.indexOf(entry.state);
  const notice = {"": 0, notify: 1, "save,notify,state": 2}[calls.join(",")];
  assert.notEqual(notice, undefined);
  add("refresh_state", [interrupted, paused], [newState]);
  add("refresh_notice", [oldState, newState, oldResume, newResume, moved, due], [notice]);
}
for (let oldState = 0; oldState < states.length; oldState++) {
  for (let mask = 0; mask < 64; mask++) {
    refreshCase(oldState, ...Array.from({length: 6}, (_, i) => bit(mask, i)));
  }
}

function finishCase(event, previous, received) {
  const item = {getReceivedBytes: () => received, getTotalBytes: () => 0};
  const entry = {id: "id", state: "progress", received: previous, total: 10, live: true, canResume: true};
  const record = {entry, item, scope: "scope"};
  finishOracle(record, ["completed", "cancelled"][event] ?? "interrupted", () => {},
    new Map([[entry.id, record]]), () => 11, core.totalOf, () => {}, () => {}, () => {});
  assert.equal(entry.live, false);
  assert.equal(entry.canResume, false);
  assert.equal(entry.endedAt, 11);
  assert.equal(entry.total, undefined);
  add("finish_state", [event], [states.indexOf(entry.state)]);
  add("finish_received", [event, previous, received], [entry.received]);
}
for (const event of [-1, 0, 1, 2, 6]) {
  for (const [previous, received] of [[0, 0], [10, 0], [0, 10], [10, 10], [10, 11], [Number.MAX_SAFE_INTEGER, 0]]) {
    finishCase(event, previous, received);
  }
}

async function controlCase(action, state, mask) {
  const flags = Array.from({length: 9}, (_, i) => bit(mask, i));
  const [disposed, found, entryLive, recordPresent, hasPath, fileOk, disposedAfter, canResume, itemOk] = flags;
  const entry = {id: "row", state: asState(state), live: entryLive, path: hasPath ? "/download" : ""};
  const callItem = () => { if (!itemOk) throw new Error("item rejected the action"); };
  const item = {pause: callItem, resume: callItem, cancel: callItem, canResume: () => canResume};
  const record = {entry, item};
  const result = await controlOracle("scope", entry.id, asAction(action), disposed, disposedAfter, fileOk, () => {},
    new Map([["scope", {entries: found ? [entry] : []}]]), () => {},
    () => found ? entry : undefined, recordPresent ? new Map([[entry.id, record]]) : new Map(),
    {showItem: () => {}, log: () => {}}, () => {});
  const reasons = {gone: 1, busy: 2, missing: 3, "not-allowed": 4};
  assert(result.ok || Object.hasOwn(reasons, result.reason));
  if (!inTable(states, state) || !inTable(actions, action)) {
    hostSide++;
    return;
  }
  add("control_code", [action, disposed, found, entryLive, recordPresent, state, hasPath,
    fileOk, disposedAfter, canResume, itemOk], [result.ok ? 0 : reasons[result.reason]]);
}

const labels = [
  "progress", "progressNoTotal", "paused", "interruptedResume", "interruptedNoResume",
  "done", "missing", "failed", "cancelled",
].map(label => "browser.library.state." + label);
function rendererCase(state, mask, action) {
  const [live, canResume, missing, web, receive, hasTotal] = Array.from({length: 6}, (_, i) => bit(mask, i));
  const entry = {state: asState(state), live, canResume, missing, total: hasTotal ? 10 : 0, received: 4};
  const allowed = desktop.downloadActionAllowed(entry, asAction(action));
  if (!inTable(states, state)) {
    hostSide += 4;
    return;
  }
  if (inTable(actions, action)) {
    add("download_action_allowed", [state, action, live, canResume, missing], [!!allowed]);
  } else {
    hostSide++;
  }
  const buttons = render(web, receive).rowButtons(entry);
  const buttonMask = buttons.reduce((mask, button) =>
    mask | 1 << (button === "receive" ? 6 : actions.indexOf(button)), 0);
  add("row_buttons", [state, live, canResume, missing, web, receive], [buttonMask]);
  add("finished", [state], [desktop.finished(entry.state)]);
  const text = desktop.stateText(entry);
  add("state_label", [state, live, canResume, missing, hasTotal], [labels.indexOf(text?.key)]);
}
for (const state of [-1, 0, 1, 2, 3, 4, 5, 6]) {
  for (const action of [-1, 0, 1, 2, 3, 4, 5, 6]) {
    for (let mask = 0; mask < 64; mask++) rendererCase(state, mask, action);
    // Exercise each control branch with exhaustive host flags when its action can inspect that state.
    if (state < 0 || state > 5) continue;
    for (let mask = 0; mask < 512; mask++) await controlCase(action, state, mask);
  }
}

function bytesCase(bytes) {
  const oracle = [desktop.bytesText(bytes)];
  if (!Number.isFinite(bytes)) {
    add("bytes_text", [bytes], oracle, "KD-2", ["invalid"]);
  } else if (!Number.isSafeInteger(bytes) || bytes < 0) {
    add("bytes_text", [bytes], oracle, "KD-1", ["invalid"]);
  } else {
    add("bytes_text", [bytes], oracle);
  }
}
const mib = 1024 * 1024;
const bytesBoundaries = new Set([
  0, 1, 1022, 1023, 1024, 1025, mib - 2, mib - 1, mib, mib + 1, 10 * mib - 1, 10 * mib, 10 * mib + 1,
  Number.MAX_SAFE_INTEGER - 1, Number.MAX_SAFE_INTEGER,
]);
// Exact .5 KB/MB ties, representable one-decimal MiB ties, and both sides of each boundary.
for (const exact of [1.5 * 1024, 99.5 * 1024, 1023.5 * 1024, 1.25 * mib, 1.75 * mib,
  9.25 * mib, 9.75 * mib, Math.floor(9.95 * mib), 10.5 * mib, 100.5 * mib]) {
  for (const delta of [-1, 0, 1, 2]) bytesBoundaries.add(exact + delta);
}
for (const bytes of bytesBoundaries) bytesCase(bytes);
for (const bytes of [NaN, Infinity, -Infinity, -1, -.5, .25, 1023.5, 1535.5, 1.25 * mib + .5,
  Number.MAX_SAFE_INTEGER + 1]) bytesCase(bytes);

function percentCase(received, total) {
  const text = desktop.stateText({state: "progress", received, total});
  assert.equal(text.key, labels[0]);
  add("percent", [received, total], [text.n]);
}
for (const [received, total] of [
  [0, 1], [1, 3], [2, 3], [1, 1000], [29, 100], [57, 100], [58, 100], [99, 100], [100, 100],
  [101, 100], [100, 1], [.29, 1], [.57, 1], [.5, 2.5], [Number.MAX_SAFE_INTEGER - 1, Number.MAX_SAFE_INTEGER],
  [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER], [1, Number.MAX_SAFE_INTEGER],
]) percentCase(received, total);

for (let i = 0; i < Number(count); i++) {
  const stateCandidate = i % 2 ? 6 + rand(1000) : rand(states.length);
  add("is_state", [stateCandidate], [core.isState(asState(stateCandidate))]);
  countCase(flag() ? (rand(2000) - 1000) / 4 : pick(counts));
  const row = {...baseRow, state: asState(rand(7)), received: flag() ? rand(100000) : pick(counts)};
  optional.forEach((field, index) => { if (flag()) row[field] = pick([optionalValues[index], ...counts]); });
  readCase(row);
  const n = rand(60);
  const rows = makeRows(n, 1 + rand(8), flag, () => rand(20) - 10);
  for (const row of rows) row[1] = rand(15);
  limitsCase(rows, rand(9), rand(10), rand(60));
  const total = rand(2 ** 24) - 100;
  totalCase(total);
  const masks = Array.from({length: 6}, flag);
  refreshCase(rand(states.length), ...masks);
  finishCase(rand(5) - 1, rand(2 ** 25), rand(2 ** 25));
  const state = rand(8) - 1;
  const action = rand(8) - 1;
  await controlCase(action, state, rand(512));
  rendererCase(state, rand(64), action);
  bytesCase(pick([rand(1024), rand(mib), mib + rand(9 * mib), rand(Number.MAX_SAFE_INTEGER)]));
  percentCase(rand(2 ** 24), 1 + rand(2 ** 24));
}

const randomEnd = cases.length;

// Fixed cases (LMAPWXWY-T1): inputs the random generator rarely makes.
const specials = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)),
  '"', "\\", "\u2028", "\u2029", "\uFEFF", "\uD800"];
readCase({...baseRow, url: ""});
for (const c of specials) {
  readCase({...baseRow, url: "https://example.test/" + c});
  readCase({...baseRow, url: c + "https://example.test/"});
  readCase({...baseRow, url: c});
}
for (const units of [core.URL_LIMIT, core.URL_LIMIT + 1]) {
  readCase({...baseRow, url: "a".repeat(units - 2) + "😀"});
  readCase({...baseRow, url: "😀" + "a".repeat(units - 2)});
}
// A state name with a control character is no state (None).
for (const name of states) {
  for (const c of specials.slice(0, 32)) {
    for (const state of [name + c, c + name]) {
      assert(!core.isState(state));
      add("is_state", [states.indexOf(state)], [false]);
      readCase({...baseRow, state});
    }
  }
}
limitsCase([], 0);
limitsCase([], 0, 0, 0);
for (const [perScope, totalMax] of [[0, 0], [0, 100], [100, 0], [4, 100], [5, 100], [6, 100], [100, 5]]) {
  limitsCase(makeRows(5, 1, () => false, i => i), 0, perScope, totalMax);
  limitsCase(makeRows(5, 1, () => true, i => i), 0, perScope, totalMax);
  limitsCase(makeRows(12, 3, i => i % 3 === 0, i => 12 - i), 1, perScope, totalMax);
}
for (const bytes of [0, 1023, 1024, Number.MAX_SAFE_INTEGER, -1]) bytesCase(bytes);
bytesCase(-0);
for (const [received, total] of [
  [NaN, 1], [Infinity, 1], [-Infinity, 1], [-0, 1], [0, Infinity], [1, -Infinity], [Infinity, Infinity], [1, -1],
]) percentCase(received, total);
process.stderr.write(`fixed ${cases.length - randomEnd}, total ${cases.length}, host-side ${hostSide}\n`);

process.stdout.write(JSON.stringify(cases));
