import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { compileFunction } from "node:vm";

const [path, seed, mode] = process.argv.slice(2);
const blob = readFileSync(path);
assert.equal(createHash("sha256").update(blob).digest("hex"),
  "77c543b193a6537daf749a6b4cc575486925a9db8dd900922a179b6a6f73e004");
const source = blob.toString().replace(/^import .*\n/gm, "").replace(/^export /gm, "");
const pinnedDue = source.match(/\.filter\(command => command\.title && (.+)\)\.map\(command =>/)[1];
const pinnedStall = source.match(/const stalled = (.+);/)[1];

function edit(text, before, after) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, () => after);
}

function load(due, stall) {
  let instrumented = edit(source, pinnedDue, due);
  instrumented = edit(instrumented, pinnedStall, stall);
  instrumented = edit(instrumented, "command.samples = [sample];",
    "command.samples = [sample]; observeHistory('reset', command.samples);");
  instrumented = edit(instrumented, "if (!base) continue;",
    "observeHistory('history', command.samples); if (!base) continue;");
  instrumented = edit(instrumented, "if (record.commands.delete(id)) adjust(-1);",
    "if (record.commands.delete(id)) { observeRemoval(id); adjust(-1); }");
  instrumented = edit(instrumented, "  return {\n    note(",
    "  observeCheck(check);\n  return {\n    note(");
  return compileFunction(stripTypeScriptTypes(instrumented) + "\nreturn createStalledCommands(deps);",
    ["Date", "process", "setInterval", "clearInterval", "runCommand", "systemPowerShellPath",
      "systemTaskkillPath", "POWERSHELL_TIMEOUT_MS", "liveEngineRoots", "deps", "observeCheck",
      "observeHistory", "observeRemoval", "probeDue", "isStalled"]);
}

const start = 10_000;
const sampleAt = start + 120_001;
const stallAt = start + 300_001;
const tick = (at, cpu, child = false, after = at) => ({ at, cpu, child, after });
const baseTick = tick(sampleAt, 0);
const fixtures = [
  ["title guard", [tick(stallAt, 0)], false],
  ["strict probe", [tick(start + 120_000, 0), baseTick]],
  ["no baseline", [tick(stallAt, 0)]],
  ["stall below", [tick(sampleAt, 0, false, start + 119_999), tick(start + 299_999, 0)]],
  // A one-millisecond wall-clock correction during the first table read makes both limits exact.
  ["stall and baseline equality", [tick(sampleAt, 0, false, start + 120_000),
    tick(start + 299_999, 0, false, start + 300_000)]],
  ["stall equality delayed baseline", [tick(start + 120_001, 0, false, start + 120_002),
    tick(start + 300_000, 0)]],
  ["quiet before then at equality", [baseTick, { event: stallAt - 179_999 },
    tick(stallAt, 0), tick(stallAt + 1, 0)]],
  ["CPU below", [baseTick, tick(stallAt, 1 - Number.EPSILON / 2)]],
  ["CPU at", [baseTick, tick(stallAt, 1)]],
  ["CPU above", [baseTick, tick(stallAt, 1 + Number.EPSILON)]],
  ["negative CPU", [tick(sampleAt, 3), tick(stallAt, 0)]],
  ["changed PID set", [baseTick, tick(stallAt, 0, true), tick(stallAt + 180_000, 0, true)]],
  ["late clock and last eligible baseline", [baseTick, tick(sampleAt + 50_000, 2),
    tick(sampleAt + 180_000, 2), tick(sampleAt + 229_999, 2, false, sampleAt + 230_000)]],
  ["unwatch even if termination fails", [baseTick, tick(stallAt, 0), tick(stallAt + 1, 0)], true, start, false],
];

async function simulate(factory, [, script, visible = true, startedAt = start, terminates = true], due, stalled) {
  let now = startedAt;
  let current;
  let check;
  let active = false;
  const trace = [];
  const row = (pid, ppid, cpu, command) => [pid, ppid, cpu, command].join("\t");
  const watcher = factory({ now: () => now }, { env: { LAIR_NEXT_PACKAGED: "1" }, platform: "win32" },
    () => { active = true; return {}; }, () => { active = false; },
    async (cmd, args) => {
      if (cmd === "table") {
        trace.push(["read", now, current.after]);
        now = current.after;
        return [row(10, 1, 0, "engine"), row(20, 10, current.cpu, "synthetic runner"),
          ...(current.child ? [row(21, 20, 0, "worker")] : [])].join("\n");
      }
      assert.equal(cmd, "terminate");
      trace.push(["terminate", args]);
      return terminates ? "" : null;
    },
    () => "table", () => "terminate", 1000, () => [{ owner: "session", pid: 10 }],
    { addNotice: (...notice) => trace.push(["notice", ...notice]), log: text => trace.push(["log", text]) },
    fn => { check = fn; },
    (action, samples) => trace.push([action, samples.map(({ at, cpu, pids }) => [at, cpu, [...pids]])]),
    id => trace.push(["remove", id]), due, stalled);

  watcher.note("session", "turn", { kind: "activity",
    activity: { kind: "command", id: "cmd", title: "synthetic runner", titleI18n: !visible, status: "running" } });
  for (const step of script) {
    if ("event" in step) {
      now = step.event;
      watcher.note("session", "turn", { kind: "message" });
    } else if (active) {
      current = step;
      now = step.at;
      await check();
    }
  }
  trace.push(["watched", active]);
  watcher.dispose();
  return trace;
}

const original = load(pinnedDue, pinnedStall);
const splice = load("probeDue(now, command.startedAt, limit.probe)",
  "isStalled(at, command.startedAt, record.lastEventAt, cpu, base.cpu, limit.stall, limit.quiet)");
const scalarDue = compileFunction("return " + pinnedDue, ["now", "command", "limit"]);
const scalarStall = compileFunction("return " + pinnedStall, ["at", "command", "record", "cpu", "base", "limit"]);
const numericDue = (now, startedAt, probe) => scalarDue(now, { startedAt }, { probe });
const numericStall = (at, startedAt, lastEventAt, cpu, baseline, stall, quiet) =>
  scalarStall(at, { startedAt }, { lastEventAt }, cpu, { cpu: baseline }, { stall, quiet });

const traces = await Promise.all(fixtures.map(fixture => simulate(original, fixture)));
const labels = trace => trace.map(([label]) => label);
assert.deepEqual(labels(traces[0]), ["watched"]);
assert.deepEqual(labels(traces[1]), ["read", "history", "watched"]);
assert.equal(traces[1][0][1], sampleAt);
assert.deepEqual(labels(traces[2]), ["read", "history", "watched"]);
for (const index of [3, 5, 8, 9]) assert.equal(traces[index].at(-1)[1], true, fixtures[index][0]);
for (const index of [4, 6, 7, 10, 11, 12, 13]) assert.equal(traces[index].at(-1)[1], false, fixtures[index][0]);
assert.ok(labels(traces[11]).includes("reset"));
assert.deepEqual(traces[12].findLast(entry => entry[0] === "history")[1].map(([at]) => at),
  [sampleAt + 50_000, sampleAt + 180_000, sampleAt + 230_000]);
assert.ok(!labels(traces[13]).includes("notice"));

const bits = new DataView(new ArrayBuffer(8));
function key(entry, args) {
  return [entry, ...args.map(value => {
    bits.setFloat64(0, value);
    return bits.getBigUint64(0).toString(16);
  })].join(" ");
}

const checked = new Map();
let replay;
if (mode === "replay") replay = JSON.parse(readFileSync(0, "utf8"));
function check(entry, args, oracle) {
  const row = key(entry, args);
  if (replay) {
    assert.ok(Object.hasOwn(replay, row), row);
    return replay[row] === "1";
  }
  const value = oracle(...args);
  checked.set(row, Number(value));
  return value;
}

for (const [index, fixture] of fixtures.entries()) {
  const actual = await simulate(splice, fixture,
    (...args) => check("probe_due", args, numericDue),
    (...args) => check("is_stalled", args, numericStall));
  assert.deepEqual(actual, traces[index], fixture[0]);
}
if (replay) {
  console.error(`ALE: replayed ${fixtures.length} full watcher traces`);
} else {
  const mutants = [
    ["inclusive probe", pinnedDue.replace(" > ", " >= "), pinnedStall],
    ["strict quiet", pinnedDue, pinnedStall.replace(">= limit.quiet", "> limit.quiet")],
    ["inclusive CPU", pinnedDue, pinnedStall.replace("< 1", "<= 1")],
    ["early clock for both", pinnedDue, pinnedStall.replaceAll("at -", "now -")],
  ];
  for (const [name, due, stall] of mutants) {
    const mutated = load(due, stall);
    const actual = await Promise.all(fixtures.map(fixture => simulate(mutated, fixture)));
    assert.notDeepEqual(actual, traces, name);
    console.error(`killed ${name}`);
  }
  console.log(checked.size);
  let state = Number(seed) >>> 0;
  const next = () => state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  for (const value of [NaN, Infinity, -Infinity, 0, -0, Number.MIN_VALUE, Number.MAX_VALUE]) {
    check("probe_due", [value, value, 0], numericDue);
    check("is_stalled", [300, 0, 120, value, 0, 300, 180], numericStall);
  }
  for (let index = 0; index < 20_000; index++) {
    const at = next() / 16;
    const probe = next() / 32;
    const stall = next() / 32;
    const quiet = next() / 32;
    const startOffset = next() % 3 - 1;
    const eventOffset = next() % 3 - 1;
    const base = next() / 1024;
    const cpu = base + (next() % 256 - 64) / 128;
    check("probe_due", [at, at - probe + startOffset, probe], numericDue);
    check("is_stalled", [at, at - stall + startOffset, at - quiet + eventOffset, cpu, base, stall, quiet], numericStall);
  }
  for (const [row, result] of checked) console.log(row, result);
}
