import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { compileFunction } from "node:vm";

const [path, seed, mode] = process.argv.slice(2);
const blob = readFileSync(path);
assert.equal(createHash("sha256").update(blob).digest("hex"),
  "f66bd30b43370e0664fed95e390c68739617fc7ea04dd5057b115fa1c6fcdc9e");
const source = blob.toString().replace(/^export /gm, "");
const names = { full: "readRemoteShared", light: "readRemoteLightShared", badge: "readBadgeShared" };
const shared = "now - current.startedAt <= SHARE_MS";
const borrow = "Date.now() - full.startedAt <= SHARE_MS";

function edit(text, before, after) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, () => after);
}

function load(text) {
  return compileFunction(stripTypeScriptTypes(text) +
    "\nreturn { readRemoteShared, readRemoteLightShared, readBadgeShared, forgetRemoteRead };",
  ["Date", "window", "Map", "eligible"]);
}

const original = load(source);
const splice = load(edit(edit(source, shared, "eligible(now, current.startedAt)"),
  borrow, "eligible(Date.now(), full.startedAt)"));
const scalar = compileFunction("return " + shared, ["now", "current", "SHARE_MS"]);
const limit = Number(source.match(/const SHARE_MS = (\d+);/)[1]);
const oracle = (now, startedAt) => scalar(now, { startedAt }, limit);

// Each read lists the samples it can consume and the expected underlying Promise id.
const read = (kind, folder, times, id, fresh = false) => ({ kind, folder, times, id, fresh });
const settle = (id, rejects = false) => ({ settle: id, rejects });
const forget = folder => ({ forget: folder });
const cases = [
  ["999, 1000, 1001 and no hit refresh", [
    read("full", "work/", [5000], 0), read("full", "work\\", [5999], 0),
    read("full", "work", [6000], 0), read("full", "work//", [6001], 1),
    read("full", "other/", [6001], 2),
  ]],
  ["rollback and forget only one normalized folder", [
    read("full", "dir", [5000], 0), read("badge", "dir/", [5000], 1),
    read("full", "elsewhere", [5000], 2), read("full", "dir/", [4000], 0),
    forget("dir\\/"), read("full", "dir/", [3999], 3), read("badge", "dir", [3999], 4),
    read("full", "elsewhere", [4000], 2),
  ]],
  ["light never supplies full; full supplies light; fresh and badge isolation", [
    read("light", "dir", [2000], 0), read("full", "dir/", [2000], 1),
    read("light", "dir", [2999], 1), read("light", "dir\\", [3000], 1),
    read("badge", "dir", [3000], 2), read("light", "dir", [3001], 3, true),
    read("full", "dir", [3002], 4, true), read("light", "dir", [3003], 4),
    read("badge", "dir/", [3003], 2),
  ]],
  ["failed full borrow samples again and stores the second timestamp", [
    read("full", "dir", [5000], 0), read("light", "dir/", [6001, 8000], 1),
    read("light", "dir", [9000, 9000], 1), read("light", "dir", [9001, 9001], 2),
  ]],
  ...[false, true].flatMap(rejects => [
    ["expired entry completion " + rejects, [
      read("full", "dir", [5000], 0), read("full", "dir/", [6001], 1),
      settle(0, rejects), read("full", "dir", [6002], 1),
      settle(1, rejects), read("full", "dir", [6003], 2),
    ]],
    ["forgotten entries across all three maps " + rejects, [
      read("light", "dir", [5000], 0), read("full", "dir", [5000], 1),
      read("badge", "dir", [5000], 2), forget(),
      read("light", "dir", [5001], 3), read("full", "dir", [5001], 4),
      read("badge", "dir", [5001], 5), settle(0, rejects), settle(1, rejects),
      settle(2, rejects), read("badge", "dir", [5002], 5), read("light", "dir", [5002], 4),
      forget("dir/"), read("light", "dir", [5003], 6), settle(3, rejects),
      read("light", "dir", [5004], 6),
    ]],
  ]),
];

async function simulate(factory, steps, eligible) {
  const trace = [];
  const identities = [];
  const requests = [];
  const sampleCounts = [];
  const namesForMap = ["full", "badge", "light"];
  let times = [];
  let samples = 0;
  class ObservedMap extends Map {
    name = namesForMap.shift();
    get(key) {
      trace.push(["lookup", this.name, key]);
      return super.get(key);
    }
  }
  const api = factory({ now() {
    const now = times[Math.min(samples++, times.length - 1)];
    trace.push(["clock", now]);
    return now;
  } }, { lair: { changes(args) {
    const id = requests.length;
    trace.push(["changes", id, args]);
    const request = Promise.withResolvers();
    requests.push(request);
    return request.promise;
  } } }, ObservedMap, eligible);
  for (const step of steps) {
    if ("forget" in step) {
      trace.push(["forget", step.forget ?? null]);
      api.forgetRemoteRead(step.forget);
    } else if ("settle" in step) {
      trace.push(["complete", step.settle, step.rejects]);
      const request = requests[step.settle];
      // A mutant can change the number of requests made by the same script.
      if (request) {
        request[step.rejects ? "reject" : "resolve"](step.settle);
        await request.promise.catch(() => {});
      }
    } else {
      times = step.times;
      samples = 0;
      const promise = api[names[step.kind]](step.folder, { fresh: step.fresh });
      const id = requests.findIndex(request => request.promise === promise);
      trace.push(["result", id]);
      identities.push(id);
      sampleCounts.push(samples);
    }
  }
  return { trace, identities, sampleCounts };
}

const bits = new DataView(new ArrayBuffer(8));
function key(now, start) {
  return ["share_eligible", ...[now, start].map(value => {
    bits.setFloat64(0, value);
    return bits.getBigUint64(0).toString(16);
  })].join(" ");
}

const replay = mode === "replay" ? JSON.parse(readFileSync(0, "utf8")) : null;
const results = new Map();
function check(now, start) {
  const row = key(now, start);
  if (replay) {
    assert.ok(Object.hasOwn(replay, row), row);
    return replay[row] === "1";
  }
  const value = oracle(now, start);
  results.set(row, Number(value));
  return value;
}

const baseline = [];
for (const [name, steps] of cases) {
  const expected = await simulate(original, steps);
  const reads = steps.filter(step => "kind" in step);
  assert.deepEqual(expected.identities, reads.map(step => step.id), name);
  assert.deepEqual(expected.sampleCounts, reads.map(step => step.times.length), name);
  for (const [id, args] of expected.trace.filter(([kind]) => kind === "changes").map(row => row.slice(1))) {
    const step = reads.find(candidate => candidate.id === id);
    assert.deepEqual(args, { kind: step.kind === "badge" ? "read-badge" : "read-remote",
      folder: step.folder, ...(step.kind === "light" ? { light: true } : {}) }, name);
  }
  assert.deepEqual(await simulate(splice, steps, check), expected, name);
  baseline.push(expected);
}
assert.deepEqual(baseline[0].trace.slice(0, 2), [["clock", 5000], ["lookup", "full", "work"]]);

if (replay) {
  console.error("ALG: replayed " + cases.length + " full request traces");
} else {
  const mutants = [
    ["strict comparison", edit(edit(source, shared, shared.replace("<=", "<")), borrow, borrow.replace("<=", "<"))],
    ["refresh timestamp on hit", edit(source, "return current.promise;",
      "{ current.startedAt = now; return current.promise; }")],
    ["share in the opposite direction", edit(source, "  return shared(pending,",
      "  const light = pendingLight.get(trim(folder));\n" +
      "  if (!options?.fresh && light && Date.now() - light.startedAt <= SHARE_MS) return light.promise;\n" +
      "  return shared(pending,")],
    ["unconditional deletion by old completion", edit(source, "if (map.get(key) === entry) map.delete(key);", "map.delete(key);")],
  ];
  for (const [label, text] of mutants) {
    const factory = load(text);
    const actual = await Promise.all(cases.map(([, steps]) => simulate(factory, steps)));
    assert.notDeepEqual(actual.map(run => run.identities), baseline.map(run => run.identities), label);
    console.error("killed " + label);
  }
  console.log(results.size);
  const special = [NaN, Infinity, -Infinity, 0, -0, Number.MIN_VALUE, Number.MAX_VALUE,
    1000 - 2 ** -43, 1000, 1000 + 2 ** -43];
  for (const now of special) for (const start of special) check(now, start);
  let state = Number(seed) >>> 0;
  const next = () => state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  for (let index = 0; index < 20_000; index++) {
    const start = next() / 16;
    const delta = [999, 1000, 1001, -1000, (next() % 40_001 - 20_000) / 16][index % 5];
    check(start + delta, start);
  }
  for (const [row, value] of results) console.log(row, value);
}
