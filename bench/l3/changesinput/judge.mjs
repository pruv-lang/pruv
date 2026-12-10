import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

// `oracleLines` is the judged Lair lines run.py cut from the pinned copy (asserted there by number and sha256);
// `copy` supplies Valibot.
const [copy, oracleLines, runner, seed = "1", randomCount = "1000"] = process.argv.slice(2);
const valibot = pathToFileURL(resolve(copy, "valibot/index.mjs")).href;
const exports = "pathSchema text128Schema text255Schema host253Schema user100Schema searchSchema settingsTextSchema plain255Schema plain4096Schema versionOrEmptySchema oidSchema folderOnly folderAndPath readGeneratedCommon readIssueNumber readFileVersion readWrite readPush readStageAll readStageFiles";
const moduleSource = 'import * as v from ' + JSON.stringify(valibot) + ';\n' + readFileSync(oracleLines, "utf8")
  + '\nexport {' + exports.replaceAll(" ", ",") + '};';
const oracle = await import("data:text/javascript;base64," + Buffer.from(stripTypeScriptTypes(moduleSource)).toString("base64"));

const wire = [];
const expected = [];
const known = {};
const isString = x => typeof x === "string";
const isObject = x => x !== null && typeof x === "object";
const view = x => Buffer.from(isString(x) ? x : "").toString("hex") || "-";
// The host's type tests, one per input shape of the port (README, "Host mapping").
const field = x => [Number(isString(x)), view(x)];
const list = x => {
  const dense = Array.isArray(x) ? Array.from(x) : [];
  const ok = Array.isArray(x) && dense.every(isString);
  return [Number(ok), ok ? dense.length : 0, ...(ok ? dense.map(view) : [])];
};
const textField = x => [x === undefined ? 0 : isString(x) ? 2 : 1, view(x)];
const versions = x => {
  const object = isObject(x) && !Array.isArray(x);
  const entries = object ? Object.entries(x) : [];
  return [x === undefined ? 0 : object ? 2 : 1, entries.length,
    ...entries.flatMap(([key, value]) => [view(key), ...field(value)])];
};
const target = t => {
  if (t === undefined) return [0];
  const o = isObject(t) ? t : {};
  return [1, ...field(o.remote), ...field(o.branch), ...field(o.oid)];
};
function record(name, args, result, kd) {
  if (kd === "lone-surrogate") {
    known[kd] = (known[kd] ?? 0) + 1;
    assert.equal(result, 1);
    return;
  }
  wire.push([name, ...args].join(" "));
  expected.push({ name, result, kd });
}
const readers = {
  folder_only: [oracle.folderOnly, r => field(r.folder)],
  folder_and_path: [oracle.folderAndPath, r => [...field(r.folder), ...field(r.path)]],
  generated: [oracle.readGeneratedCommon, r => [Number(r.kind === "save-generated-image"),
    ...field(r.sessionId), ...field(r.turnId), ...field(r.path), ...field(r.targetSessionId)]],
  issue_number: [oracle.readIssueNumber, r => [...field(r.folder), Number(Number.isSafeInteger(r.number)),
    Number.isSafeInteger(r.number) ? r.number : 0]],
  file_version: [oracle.readFileVersion, r => [...field(r.folder), ...field(r.path), ...field(r.id), ...textField(r.base)], "base"],
  write: [oracle.readWrite, r => [...field(r.folder), ...field(r.path), ...field(r.text), ...field(r.version)]],
  push: [oracle.readPush, r => [...field(r.folder), ...target(r.target), ...list(r.target?.urls)], "target"],
  stage_all: [oracle.readStageAll, r => [...field(r.folder), ...versions(r.versions)], "versions"],
  stage_files: [oracle.readStageFiles, r => [...field(r.folder), ...list(r.paths), ...versions(r.versions)], "versions"],
};
function request(name, r, kd) {
  const [read, flatten, optional] = readers[name];
  const parsed = read(r);
  const code = !parsed ? 0 : (optional && Object.hasOwn(parsed, optional)) || parsed.kind === "generated-attach" ? 2 : 1;
  record(name, flatten(r), code, kd);
}

function sized(unit, length) {
  return unit.repeat(Math.floor(length / unit.length)) + "x".repeat(length % unit.length);
}
for (const [key, max, empty, plain] of [
  ["pathSchema", 4096, false, false], ["text128Schema", 128, false, false],
  ["text255Schema", 255, false, false], ["host253Schema", 253, false, false],
  ["user100Schema", 100, false, false], ["searchSchema", 2000, true, false],
  ["settingsTextSchema", 4096, true, false], ["plain255Schema", 255, false, true],
  ["plain4096Schema", 4096, false, true],
]) {
  const strings = ["", "x", "\0", "x\r", "\nx", "\u2028",
    ...["a", "é", "한", "😀"].flatMap(unit => [max - 1, max, max + 1].map(n => sized(unit, n)))];
  for (const s of strings) {
    record("text_ok", [view(s), max, +empty, +plain], +oracle.fits(oracle[key], s));
    record("text_units", [view(s)], s.length);
  }
}
record("text_ok", [], +oracle.fits(oracle.pathSchema, "\ud800"), "lone-surrogate");

const folder = "/tmp", path = "p", id = "A0123456-1234-1234-1234-123456789abc";
const oid = "a".repeat(40);
const target0 = { remote: "origin", branch: "main", oid, urls: ["é"] };
const valid = {
  folder_only: { folder }, folder_and_path: { folder, path },
  generated: { kind: "generated-attach", sessionId: id, turnId: id, path, targetSessionId: id },
  issue_number: { folder, number: 1 }, file_version: { folder, path, id, base: id },
  write: { folder, path, text: "", version: oid }, push: { folder, target: target0 },
  stage_all: { folder, versions: { p: "" } }, stage_files: { folder, paths: [path], versions: { p: "" } },
};
for (const [name, base] of Object.entries(valid)) {
  request(name, base);
  for (const key of Object.keys(base)) {
    for (const value of [undefined, null, 123, {}, [], "", "bad", "\0", "\r\n", "한😀"]) {
      request(name, { ...base, [key]: value });
    }
  }
}
request("generated", { ...valid.generated, kind: "save-generated-image", targetSessionId: null });
for (const s of [id, id.toLowerCase(), id + "\n", id.replace("-", "_"), id.replace("A", "g"), ""]) {
  record("id_ok", [view(s)], +oracle.fits(oracle.idSchema, s));
}
for (const n of [-1, 0, 1, 2, 2147483646, 2147483647, 2147483648, 1.5, Number.MAX_SAFE_INTEGER + 1]) {
  request("issue_number", { folder, number: n });
}
for (const length of [0, 39, 40, 41, 63, 64, 65]) {
  for (const s of ["a".repeat(length), "A".repeat(length), "a".repeat(length) + "\n"]) {
    record("version_or_empty_ok", [view(s)], +oracle.fits(oracle.versionOrEmptySchema, s));
    record("oid_ok", [view(s)], +oracle.fits(oracle.oidSchema, s));
    record("version_hex_ok", [view(s)], +Boolean(oracle.readWrite({ folder, path, text: "", version: s })));
    request("write", { ...valid.write, version: s });
  }
}
for (const n of [2097151, 2097152, 2097153]) {
  request("write", { ...valid.write, text: "\0" + sized("😀", n - 1) });
}
for (const n of [0, 31, 32, 33]) request("push", { folder, target: { ...target0, urls: Array(n).fill("u") } });
for (const [key, values] of Object.entries({
  remote: ["-origin", "x\n", "x\0", ...[254, 255, 256].map(n => sized("😀", n))],
  branch: ["-main", "x\r", ...[254, 255, 256].map(n => sized("한", n))],
  oid: ["a".repeat(64), "A".repeat(40), "", null],
  urls: [[null], [""], ["x\n"], ["x\0"], ...[4095, 4096, 4097].map(n => [sized("😀", n)])],
})) for (const value of values) request("push", { folder, target: { ...target0, [key]: value } });
request("push", { folder, target: Object.assign([], target0) });
request("push", { folder, target: { ...target0, urls: Array(1) } }, "sparse-array");
request("stage_files", { folder, paths: Array(1) }, "sparse-array");
for (const n of [0, 1, 1999, 2000, 2001]) request("stage_files", { folder, paths: Array(n).fill(path) });
for (const [name, cap] of [["stage_files", 2000], ["stage_all", 5000]]) {
  for (const n of [0, cap - 1, cap, cap + 1]) {
    request(name, { ...valid[name], versions: Object.fromEntries(Array.from({ length: n }, (_, i) => ["p" + i, ""])) });
  }
  for (const xp of ["", "x\0", "x\r", sized("😀", 4097)]) request(name, { ...valid[name], versions: { [xp]: "" } });
  for (const value of ["", null, "A".repeat(64), "a".repeat(64)]) request(name, { ...valid[name], versions: { p: value } });
}
// Fixed cases (inputs the random generator rarely makes).
const beforeFixed = expected.length;
for (let c = 0; c < 32; c++) {
  const x = "a" + String.fromCharCode(c);
  request("folder_only", { folder: x });
  request("folder_and_path", { folder, path: x });
  request("file_version", { ...valid.file_version, id: x });
  request("push", { folder, target: { ...target0, remote: x } });
  request("push", { folder, target: { ...target0, branch: x } });
  request("push", { folder, target: { ...target0, urls: [x] } });
  request("stage_all", { folder, versions: { [x]: "" } });
  request("stage_all", { folder, versions: { p: x } });
}
request("folder_only", { folder: "" });
request("folder_and_path", { folder, path: "" });
request("file_version", { ...valid.file_version, id: "" });
for (const base of [undefined, null, 7, ""]) request("file_version", { ...valid.file_version, base });
for (const t of [undefined, null, Object.assign([], target0)]) request("push", { folder, target: t });
for (const key of Object.keys(target0)) {
  const t = { ...target0 };
  delete t[key];
  request("push", { folder, target: t });
}
request("push", { folder, target: { ...target0, remote: "-x" } });
for (const urls of ["u", {}, null, [1], [], Array(32).fill("u"), Array(33).fill("u")]) {
  request("push", { folder, target: { ...target0, urls } });
}
const entries = n => Object.fromEntries(Array.from({ length: n }, (_, i) => ["k" + i, ""]));
for (const v of [undefined, null, [], {}, entries(5000), entries(5001), { p: 1 }]) request("stage_all", { folder, versions: v });
for (const n of [0, 1, 2000, 2001]) request("stage_files", { folder, paths: Array(n).fill(path) });
for (const number of [0, 1, 2147483647, 2147483648, 1.5]) request("issue_number", { folder, number });
for (const n of [40, 64]) request("write", { ...valid.write, version: "a".repeat(n - 1) + "A" });
const fixed = expected.length - beforeFixed;
let state = Number(seed) >>> 0;
const random = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 4294967296;
const choose = xs => xs[Math.floor(random() * xs.length)];
for (let i = 0; i < Number(randomCount); i++) {
  const name = choose(Object.keys(valid));
  const r = { ...valid[name] };
  const key = choose(Object.keys(r));
  r[key] = choose([r[key], undefined, null, random() * 20, [path], { p: null },
    Array.from({ length: Math.floor(random() * 100) }, () => choose(["a", "é", "한", "😀", "\0", "\r", "\n"])).join("")]);
  request(name, r);
}
const child = spawnSync(runner, [], { input: wire.join("\n") + "\n", encoding: "utf8", maxBuffer: 8 * 1024 * 1024 });
if (child.error) throw child.error;
assert.equal(child.status, 0, child.stderr);
const actual = child.stdout.trimEnd().split("\n");
assert.equal(actual.length, expected.length);
const mismatches = [];
for (const [i, row] of expected.entries()) {
  const got = Number(actual[i]);
  if (row.kd && got === 0 && row.result === 2 - Number(row.name === "stage_files")) {
    known[row.kd] = (known[row.kd] ?? 0) + 1;
  } else if (row.kd || got !== row.result) {
    mismatches.push({ i, ...row, got });
  }
}
console.log(JSON.stringify({ cases: actual.length, fixed, differences: mismatches.length, known, first: mismatches.slice(0, 8) }));
