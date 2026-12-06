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
  "src/backend/requests/common.ts": [
    [
      71,
      71
    ]
  ],
  "src/shared/input-limits.ts": [
    [
      3,
      3
    ]
  ],
  "src/shared/project.ts": [
    [
      8,
      8
    ]
  ],
  "src/backend/inputs/common.ts": [
    [
      26,
      26
    ],
    [
      28,
      28
    ],
    [
      89,
      91
    ],
    [
      94,
      94
    ],
    [
      103,
      103
    ],
    [
      121,
      121
    ]
  ],
  "src/backend/inputs/folders.ts": [
    [
      12,
      162
    ]
  ]
};
const digests = {
  "src/backend/requests/common.ts": "087ed24574e6e90557854ef9f787ff1b265e870adafcf084cde008727621e888",
  "src/shared/input-limits.ts": "30c30c8e3a7a1fc78aa0dd4d58b737905eca39b6c9411375460acf67d24154e4",
  "src/shared/project.ts": "cd31d85b6d9678107698ef565e525f4308d626281ae6b82024a49970258e3c72",
  "src/backend/inputs/common.ts": "2390318a7ed20ae4f9e4ecb9eae120d7f83ec3a155c09a2ccbd10cfc8c4d073f",
  "src/backend/inputs/folders.ts": "77ec83cc178c88bf64f63dd7d9eccb1c002c86d5ae0bcf5b5aa6781253fa5a8e",
  "valibot/index.mjs": "cc7a8f7551082a19178f8e553e34fd23bea774113e3bcc4b914abc91f19a5cd0"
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
const { FOLDERS_INPUTS: readers, WireError } = await import(
  "data:text/javascript;base64," + Buffer.from(stripTypeScriptTypes(source)).toString("base64")
);

const string = value => typeof value === "string";
const object = value => value !== null && typeof value === "object";
const flag = value => value === undefined ? 0 : value === false ? 1 : value === true ? 2 : 3;
const optional = value => value === undefined ? 0 : value === null ? 1 : string(value) ? 2 : 3;
const absolute = value => Number(string(value) && isAbsolute(value));
const hex = value => Buffer.from(string(value) ? value : "").toString("hex") || "-";
const text = value => [hex(value), Number(string(value))];
const path = value => [...text(value), absolute(value)];
const optionalPath = value => [optional(value), hex(value), absolute(value)];
const name = value => text(string(value) ? value.normalize("NFC") : value);
const place = value => [
  value === undefined ? 0 : value === "new" ? 1 : object(value) ? 2 : 3,
  ...path(value?.path), flag(value?.trust),
];
const ids = xs => [xs.length, ...Array.from(xs, hex)];
const nums = xs => [xs.length, ...xs];
const array = value => Array.isArray(value) ? value : [];
const projectFolders = value => {
  const xs = array(value);
  return [Number(Array.isArray(value)), ...ids(xs),
    ...nums(Array.from({length: xs.length}, (_, i) => i in xs ? absolute(xs[i]) || 2 : 0))];
};

const encoders = {
  "create-session-folder": r => [...name(r.name), ...place(r.place)],
  "set-session-folder-path": r => [hex(r.folderId), ...place(r.place)],
  "set-folder-root": r => path(r.path),
  "rename-session-folder": r => [hex(r.folderId), ...name(r.name)],
  "remove-session-folder": r => [hex(r.folderId)],
  "move-session-folder": r => [hex(r.sessionId), optional(r.folderId), hex(r.folderId)],
  "reorder-session-folders": r => [Number(Array.isArray(r.folderIds)), ...ids(array(r.folderIds))],
  "add-project": r => [...path(r.path), flag(r.trust)],
  "inspect-imported-folders": () => [],
  "list-chat-folder-projects": () => [],
  "map-imported-folders": r => {
    const xs = array(r.items);
    const facts = Array.from({length: xs.length}, (_, i) => {
      if (!(i in xs)) return 0;
      const item = xs[i];
      if (!object(item)) return 2;
      return item.create === undefined ? 1 : 3;
    });
    return [Number(Array.isArray(r.items)), Number(typeof r.trust === "boolean"),
      ...ids(Array.from(xs, item => item?.folderId)), ...ids(Array.from(xs, item => item?.path)),
      ...nums(facts), ...nums(Array.from(xs, item => absolute(item?.path)))];
  },
  "remove-project": r => [hex(r.projectId)],
  "set-project-folders": r => [hex(r.projectId), ...projectFolders(r.folders)],
  "relocate-project": r => [hex(r.projectId), ...path(r.path), optional(r.expectFrom), optional(r.planId),
    flag(r.trust), flag(r.broad), flag(r.dryRun)],
  "rename-project": r => [hex(r.projectId), ...text(r.name), optional(r.expectFrom), optional(r.planId), flag(r.dryRun)],
  "inspect-folder-scope": r => path(r.path),
  "set-session-project": r => [hex(r.sessionId), optional(r.projectId), hex(r.projectId)],
  "relocate-session": r => [hex(r.sessionId), ...optionalPath(r.projectPath), flag(r.noFolder),
    ...optionalPath(r.expectFrom), optional(r.projectId), hex(r.projectId), optional(r.undoOf), hex(r.undoOf)],
  "folder-status": r => path(r.path),
  "set-workspace": r => text(r.path),
};
assert.deepEqual(Object.keys(encoders).sort(), Object.keys(readers).sort());

const wire = [];
const expected = [];
const labels = [];
const controls = {
  "wireWork.request.folderNameControl": "-1",
  "wireWork.request.folderNameLength": "-2",
  "wireWork.request.folderPlace": "-3",
};
function oracle(kind, request) {
  try {
    const result = readers[kind](request);
    if (result === undefined) return "0";
    if (kind !== "create-session-folder" && kind !== "rename-session-folder") return "1";
    const normalized = request.name.normalize("NFC");
    const start = Buffer.byteLength(normalized) - Buffer.byteLength(normalized.trimStart());
    return ["1", start, start + Buffer.byteLength(result.name)].join(" ");
  } catch (error) {
    if (!(error instanceof WireError) || !(error.detail.key in controls)) throw error;
    return controls[error.detail.key];
  }
}

const id = "abcdef00-0000-0000-0000-000000000000";
const defaults = {
  sessionId: id, folderId: id, projectId: id, name: "  example  ", path: "/folder", place: "new",
  folderIds: [id], projectPath: "/folder", folders: ["/folder"], items: [{folderId: id, path: "/folder"}],
};
function caseFor(kind, patch, label, spec) {
  const request = { ...defaults, ...(kind === "map-imported-folders" ? {trust: false} : {}), ...patch, kind };
  const want = oracle(kind, request);
  if (spec !== undefined) assert.equal(want, spec, kind + " / " + label);
  wire.push([kind.replaceAll("-", "_") + "_verdict", ...encoders[kind](request)].join(" "));
  expected.push(want);
  labels.push(kind + " / " + label);
}

const names = [undefined, null, 0, "", " ", "a", "e\u0301", " \u0301", "\ufeff\u3000x\u00a0",
  "\u1680\u2000\u200a\u202f\u205f", "a\u2000b", "\u0085", "\u180e", "\u200b", "\uD800", "\uDC00",
  ...[0, 9, 10, 13, 31, 127, 128, 159, 0x2028, 0x2029].map(n => "x" + String.fromCodePoint(n)),
  "x".repeat(61) + "\0", ...[59, 60, 61].map(n => "  " + "x".repeat(n) + "  "),
  ...[29, 30, 31].map(n => "\u3000" + "😀".repeat(n) + "\u3000")];
const paths = [undefined, null, 0, "", ".", "C:\\folder", "/", "/x\0y", "/é", "/\uD800",
  ...[8190, 8191, 8192].flatMap(n => ["/" + "é".repeat(n), "/" + "x".repeat(n)]),
  "/" + "😀".repeat(4095) + "x", "/" + "😀".repeat(4096)];
const idValues = [undefined, null, 0, id, id.toUpperCase(), id.slice(1), id + "\n", id.replace("-", "0"), id.replace("a", "g")];
const flags = [undefined, true, false, null, 1, "true"];
const items = count => Array.from({length: count}, () => ({folderId: id, path: "/"}));
const itemArray = Object.assign([], {folderId: id, path: "/"});
const fields = {
  name: names, path: paths, folderId: idValues, sessionId: idValues, projectId: idValues, undoOf: idValues,
  projectPath: paths, expectFrom: paths, planId: [undefined, "", "plan", null, 1],
  trust: flags, broad: flags, dryRun: flags, noFolder: flags,
  place: [undefined, null, 1, "new", "NEW", {}, itemArray, ...paths.map(path => ({path})),
    ...flags.map(trust => ({path: "/", trust})), {path: "/", broad: "ignored"}],
  folderIds: [undefined, {}, [], [id, id], [null], new Array(1), [undefined],
    ...[999, 1000, 1001].map(n => Array(n).fill(id))],
  items: [undefined, {}, [], [null], [undefined], new Array(1), [itemArray], [ {folderId: id, path: "/", create: undefined} ],
    ...[false, true, null].map(create => [{folderId: id, path: "/", create}]),
    ...[99, 100, 101].map(items), ...paths.map(path => [{folderId: id, path}]), ...idValues.map(folderId => [{folderId, path: "/"}])],
  folders: [undefined, {}, [], new Array(8), new Array(9), ...[7, 8, 9].map(n => Array(n).fill("/")),
    ...paths.map(p => [p])],
};
const used = {
  "create-session-folder": ["place", "name"], "set-session-folder-path": ["folderId", "place"],
  "set-folder-root": ["path"], "rename-session-folder": ["folderId", "name"], "remove-session-folder": ["folderId"],
  "move-session-folder": ["sessionId", "folderId"], "reorder-session-folders": ["folderIds"],
  "add-project": ["path", "trust", "broad"], "inspect-imported-folders": [], "list-chat-folder-projects": [],
  "map-imported-folders": ["trust", "items"], "remove-project": ["projectId"],
  "set-project-folders": ["projectId", "folders", "broad"],
  "relocate-project": ["projectId", "path", "expectFrom", "planId", "trust", "broad", "dryRun"],
  "rename-project": ["projectId", "name", "expectFrom", "planId", "dryRun"],
  "inspect-folder-scope": ["path"], "set-session-project": ["sessionId", "projectId"],
  "relocate-session": ["sessionId", "projectPath", "noFolder", "expectFrom", "projectId", "undoOf"],
  "folder-status": ["path"], "set-workspace": ["path"],
};
for (const [kind, keys] of Object.entries(used)) {
  caseFor(kind, {}, "defaults");
  for (const field of keys) {
    fields[field].forEach((value, i) => caseFor(kind, {[field]: value}, field + " #" + i));
  }
}
caseFor("create-session-folder", {place: null, name: "\0"}, "place before name", "-3");
caseFor("rename-session-folder", {folderId: null, name: "\0"}, "id before name", "0");
caseFor("set-session-folder-path", {folderId: null, place: null}, "id before place", "0");
caseFor("relocate-session", {projectPath: undefined, noFolder: true, projectId: null}, "no folder", "1");
caseFor("relocate-session", {projectPath: "relative", noFolder: true}, "present path still validated", "0");
caseFor("map-imported-folders", {items: new Array(100)}, "sparse at limit", "1");
caseFor("set-project-folders", {folders: ["/", , "/xyz"]}, "sparse accepted", "1");
caseFor("reorder-session-folders", {folderIds: [id, , id]}, "sparse rejected by valibot", "0");

let state = BigInt.asUintN(64, BigInt(seed));
function pick(xs) {
  state = BigInt.asUintN(64, state * 6364136223846793005n + 1442695040888963407n);
  return xs[Number((state >> 32n) % BigInt(xs.length))];
}
const kinds = Object.keys(used);
for (let i = 0; i < Number(randomCount); i++) {
  const kind = pick(kinds);
  const patch = {};
  for (const field of used[kind]) {
    if (pick([true, false])) {
      patch[field] = pick(fields[field]);
      if (field === "name" && pick([true, false])) {
        patch.name = Array.from({length: pick([0,1,2,29,30,59,60,61,62])},
          () => pick(["a", "e\u0301", " ", "😀", "é", "\ufeff", "\u2000", "\t"])).join("");
      }
    }
  }
  caseFor(kind, patch, "random #" + i);
}

const actual = spawnSync(runner, [], {input: wire.join("\n") + "\n", encoding: "utf8", maxBuffer: 32 * 1024 * 1024});
if (actual.error) throw actual.error;
assert.equal(actual.status, 0, actual.stderr);
const replies = actual.stdout.trimEnd().split("\n");
assert.equal(replies.length, expected.length);
const differences = replies.flatMap((got, i) => got === expected[i] ? [] :
  [{case: labels[i], expected: expected[i], got}]);
console.log(JSON.stringify({cases: replies.length, differences: differences.length, known: 0, first: differences[0] ?? null}));
