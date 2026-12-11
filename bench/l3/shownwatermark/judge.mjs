import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { EventEmitter } from "node:events";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const [sourceRoot, out, ...runners] = process.argv.slice(2);
const source = readFileSync(join(sourceRoot, "src/desktop/remote-status-shown.ts"), "utf8");
const host = source.match(/^export function createRemoteStatusShown\(.*?^}/ms)[0].replace(/^export /, "");
function replaceOnce(source, before, after) {
  assert.equal(source.split(before).length, 2, before);
  return source.replace(before, after);
}
const raised = "Math.max(waiting.target, sent)";
const shown = "Math.max(shownBy.get(ctx) ?? 0, seq)";
function compile(source) {
  // Jump to the safe integer boundary in a synthetic fixture without billions of sends.
  const seeded = replaceOnce(source, "let sent = 0;", "let sent = initialSent;");
  return Function("Math", "advance", "initialSent", "setTimeout", "clearTimeout",
    stripTypeScriptTypes(seeded) + "\nreturn createRemoteStatusShown;",
  );
}
const original = compile(host);
const substituted = compile(replaceOnce(replaceOnce(host, raised, "advance(waiting.target, sent)"),
  shown, "advance(shownBy.get(ctx) ?? 0, seq)"));

class TestEvents extends EventEmitter {
  constructor(label, trace) {
    super();
    this.label = label;
    this.trace = trace;
  }

  once(event, listener) {
    this.trace.push(["once", this.label, event]);
    return super.once(event, listener);
  }

  off(event, listener) {
    const result = super.off(event, listener);
    this.trace.push(["off", this.label, event, this.listenerCount(event)]);
    return result;
  }
}

function clock(trace) {
  let now = 0;
  let id = 0;
  const timers = new Map();
  return {
    get now() { return now; },
    setTimeout(callback, delay) {
      const timer = ++id;
      timers.set(timer, { at: now + delay, callback });
      trace.push(["timer", timer, delay]);
      return timer;
    },
    clearTimeout(timer) {
      trace.push(["clear", timer, timers.delete(timer)]);
    },
    async tick(delta) {
      const end = now + delta;
      for (;;) {
        const next = [...timers].filter(([, timer]) => timer.at <= end)
          .sort(([idA, a], [idB, b]) => a.at - b.at || idA - idB)[0];
        if (!next) break;
        const [timer, { at, callback }] = next;
        timers.delete(timer);
        now = at;
        trace.push(["fire", timer, now]);
        callback();
        await Promise.resolve();
      }
      now = end;
    },
  };
}

async function execute(make, fixture, select = Math.max) {
  const trace = [];
  const calls = [];
  const time = clock(trace);
  const pages = new Map();
  const listeners = new Set();
  let focus = "a";
  for (const pageId of ["a", "b"]) {
    const ctx = { pageId };
    const window = new TestEvents(`${pageId}.window`, trace);
    const contents = new TestEvents(`${pageId}.contents`, trace);
    const state = { visible: true, minimized: false, destroyed: false, crashed: false };
    window.isDestroyed = () => state.destroyed;
    window.isVisible = () => state.visible;
    window.isMinimized = () => state.minimized;
    contents.isDestroyed = () => state.destroyed;
    contents.isCrashed = () => state.crashed;
    pages.set(pageId, { ctx, window, contents, state });
  }
  const registry = {
    lastFocused(scope) {
      assert.equal(scope, "local");
      return pages.get(focus);
    },
    entry(ctx) { return pages.get(ctx.pageId); },
    onRemove(listener) {
      listeners.add(listener);
      trace.push(["subscribe", listeners.size]);
      return () => {
        listeners.delete(listener);
        trace.push(["unsubscribe", listeners.size]);
      };
    },
  };
  function recorded(previous, sequence) {
    const result = select(previous, sequence);
    calls.push([previous, sequence, result]);
    return result;
  }
  const api = make({ max: recorded }, recorded, fixture.initialSent ?? 0,
    time.setTimeout, time.clearTimeout)({ registry, log: line => trace.push(["log", time.now, line]) });
  const identities = new Map();
  let wait = 0;
  for (const [op, a, b, c] of fixture.steps) {
    switch (op) {
      case "send":
        for (let n = 0; n < a; n++) trace.push(["sent", api.nextSeq()]);
        break;
      case "wait": {
        const promise = api.wait();
        if (!identities.has(promise)) identities.set(promise, identities.size + 1);
        const ticket = ++wait;
        trace.push(["wait", ticket, identities.get(promise)]);
        promise.then(() => trace.push(["settled", ticket, time.now]));
        break;
      }
      case "ack":
        trace.push(["ack", a, b]);
        api.onShown(pages.get(a)?.ctx ?? null, b);
        break;
      case "focus":
        focus = a;
        break;
      case "tick":
        await time.tick(a);
        break;
      case "remove": {
        const page = pages.get(a);
        pages.delete(a);
        for (const listener of listeners) listener(page.ctx);
        break;
      }
      case "state":
        pages.get(a).state[b] = c;
        break;
      case "event":
        pages.get(a)[b].emit(c);
        break;
      default:
        throw new Error(op);
    }
    await Promise.resolve();
  }
  trace.push(["remaining-registry-listeners", listeners.size]);
  for (const { ctx, window, contents } of pages.values()) {
    trace.push(["remaining-event-listeners", ctx.pageId,
      window.listenerCount("hide"), window.listenerCount("minimize"),
      window.listenerCount("closed"), contents.listenerCount("render-process-gone")]);
  }
  return { trace, calls };
}

const safe = Number.MAX_SAFE_INTEGER;
const fixed = new Map([
  ["raised-target-pinned-page", { steps: [
    ["send", 1], ["wait"], ["send", 1], ["focus", "b"], ["wait"],
    ["ack", "a", -3], ["ack", "a", 1], ["ack", "a", 1], ["ack", "b", 2],
    ["tick", 3001], ["ack", "missing", 2], ["ack", "a", 3], ["ack", "a", 1.5],
    ["ack", "a", "2"], ["ack", "a", NaN], ["ack", "a", Infinity],
    ["ack", "a", 2], ["tick", 119], ["tick", 1], ["wait"],
  ] }],
  ["remove-pinned-page", { steps: [
    ["send", 1], ["wait"], ["focus", "b"], ["remove", "b"], ["tick", 5],
    ["remove", "a"], ["tick", 0], ["tick", 3000],
  ] }],
  ["nonregressing-watermark", { steps: [
    ["send", 2], ["ack", "a", 2], ["ack", "a", 1], ["wait"], ["tick", 3000],
    ["focus", "b"], ["ack", "b", 1], ["wait"], ["ack", "b", 2], ["tick", 120],
  ] }],
  ["signed-zero", { steps: [
    ["ack", "a", -0], ["ack", "b", -0], ["wait"], ["send", 1], ["wait"],
    ["ack", "a", -0], ["tick", 3000], ["ack", "a", 1], ["tick", 120],
  ] }],
  ["accepted-unsafe-integers", { initialSent: safe - 1, steps: [
    ["wait"], ["send", 2], ["focus", "b"], ["wait"], ["ack", "a", -(safe + 1)],
    ["ack", "a", safe], ["ack", "b", safe + 1], ["tick", 3001],
    ["ack", "a", safe + 1], ["tick", 120], ["focus", "a"], ["wait"],
  ] }],
  ["no-eligible-page", { steps: [
    ["send", 1], ["focus", "missing"], ["wait"], ["focus", "a"],
    ["state", "a", "visible", false], ["wait"], ["state", "a", "visible", true],
    ["state", "a", "minimized", true], ["wait"], ["state", "a", "minimized", false],
    ["state", "a", "destroyed", true], ["wait"], ["state", "a", "destroyed", false],
    ["state", "a", "crashed", true], ["wait"], ["tick", 3001],
  ] }],
  ...[["window", "hide"], ["window", "minimize"], ["window", "closed"], ["contents", "render-process-gone"]]
    .map(([target, event]) => [event, { steps: [
      ["send", 1], ["wait"], ["event", "a", target, event], ["tick", 0], ["tick", 3000],
    ] }]),
]);

const seed = 28001;
let state = seed;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 5) % n;
}
function magnitude() {
  return random(2 ** 21) * 2 ** 32 + random(2 ** 32);
}
const scalarPairs = [[-safe, safe], [safe, -safe], [-safe, -safe], [safe, safe],
  [0, 0], [0, -1], [-1, 0], [-2, -5], [-5, -2]];
for (let i = 0; i < 20_000; i++) {
  const a = magnitude();
  const b = i % 7 === 0 ? a : magnitude();
  scalarPairs.push([random(2) ? a : -a, random(2) ? b : -b]);
}
const writePacket = (name, pairs) => writeFileSync(join(out, name),
  pairs.map(row => row.join(" ")).join("\n") + "\n");
const expected = pairs => pairs.map(([a, b]) => Math.max(a, b));
writePacket("input.txt", scalarPairs);
const sum = expected(scalarPairs).reduce((total, value) => total + BigInt(value), 0n);
writeFileSync(join(out, "checksum.txt"), String(BigInt.asIntN(64, 4096n * sum)));
if (runners[0] === "--prepare") process.exit(0);

const cases = [...fixed];
for (let i = 0; i < 20_000; i++) {
  const first = 1 + random(6);
  const extra = 1 + random(5);
  const [page, other] = random(2) ? ["a", "b"] : ["b", "a"];
  const steps = [
    ["focus", page], ["send", first], ["ack", page, random(first + 2) - 1],
    ["wait"], ["send", extra], ["focus", other], ["wait"],
    ["ack", other, first + extra], ["ack", page, random(first + extra + 2) - 1],
    ["tick", random(3030)],
  ];
  if (random(4) === 0) steps.push(["remove", page]);
  else steps.push(["ack", page, first + extra]);
  steps.push(["tick", 120], ["wait"], ["tick", 3001]);
  cases.push([`seeded-${i}`, { steps }]);
}

const oracle = [];
const hostPairs = [];
let fallback = 0;
const isSafe = (a, b) => Number.isSafeInteger(a) && Number.isSafeInteger(b);
for (const [, fixture] of cases) {
  const result = await execute(original, fixture);
  oracle.push(result);
  for (const [a, b] of result.calls) {
    if (isSafe(a, b)) hostPairs.push([a, b]);
    else fallback++;
  }
}

const find = (name, kind) => oracle[[...fixed.keys()].indexOf(name)].trace.filter(line => line[0] === kind);
assert.deepEqual(find("raised-target-pinned-page", "wait"), [["wait", 1, 1], ["wait", 2, 1], ["wait", 3, 2]]);
assert.deepEqual(find("raised-target-pinned-page", "settled"), [
  ["settled", 1, 3121], ["settled", 2, 3121], ["settled", 3, 3121],
]);
assert.equal(find("raised-target-pinned-page", "log")[0][1], 3000);
assert.deepEqual(find("raised-target-pinned-page", "off").map(event => event[3]), [0, 0, 0, 0]);
assert.deepEqual(find("remove-pinned-page", "settled"), [["settled", 1, 5]]);
assert.deepEqual(find("nonregressing-watermark", "settled"), [["settled", 1, 0], ["settled", 2, 3120]]);
assert.deepEqual(find("accepted-unsafe-integers", "settled"), [
  ["settled", 1, 3121], ["settled", 2, 3121], ["settled", 3, 3121],
]);
const [negativeZero, oldZero] = [oracle[3].calls[0][1], oracle[3].calls[0][2]];
assert.ok(Object.is(negativeZero, -0) && Object.is(oldZero, 0));
assert.equal(fallback, 4);
const paired = [...scalarPairs, ...hostPairs];
const packet = paired.map(row => row.join(" ")).join("\n") + "\n";
const answers = expected(paired);
for (const runner of runners) {
  const native = spawnSync(runner, [], { input: packet, encoding: "utf8", timeout: 15000, maxBuffer: 8 << 20 });
  assert.equal(native.status, 0, native.error?.message || native.stderr);
  const actual = native.stdout.trimEnd().split("\n").map(Number);
  assert.deepEqual(actual, answers, runner);
  let at = scalarPairs.length;
  for (const [i, [name, fixture]] of cases.entries()) {
    const observed = await execute(substituted, fixture, (a, b) => {
      if (!isSafe(a, b)) return Math.max(a, b);
      const input = hostPairs[at - scalarPairs.length];
      assert.deepEqual([a, b], input, name);
      return actual[at++];
    });
    assert.deepEqual(observed, oracle[i], name);
  }
  assert.equal(at, paired.length);
  console.log(`PASS ${runner.split("/").at(-1)}: ${cases.length} full host traces; ${scalarPairs.length} direct pairs; ${hostPairs.length} safe host calls; ${fallback} JS fallback calls`);
}

for (const [name, rewrite, witness] of [
  ["last-ack-wins", replaceOnce(host, shown, "seq"), "nonregressing-watermark"],
  ["keep-old-target", replaceOnce(host, raised, "waiting.target"), "raised-target-pinned-page"],
  ["wrong-page-finishes", replaceOnce(host, "waiting.ctx.pageId === ctx.pageId && ", ""), "raised-target-pinned-page"],
]) {
  const i = [...fixed.keys()].indexOf(witness);
  const mutant = await execute(compile(rewrite), fixed.get(witness));
  assert.notDeepEqual(mutant.trace, oracle[i].trace, name);
  console.log(`MUTANT ${name} killed on ${witness}`);
}
console.log(`ORACLE seed=${seed} scenarios=${cases.length}, fixed=${fixed.size}`);
