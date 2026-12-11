import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { compileFunction } from "node:vm";

const [path, seed, mode] = process.argv.slice(2);
const blob = readFileSync(path);
assert.equal(createHash("sha256").update(blob).digest("hex"),
  "4bce62cc50060ab75323657130da7dbf898acf8b5fd181079ba7618e2a6ea39a");
const source = blob.toString().replace(/^import\s+[\s\S]*?;\n/gm, "").replace(/^export /gm, "");
const recentExpr = source.match(/const recent = (.+);/)[1];
const delayExpr = source.match(/void poll\(\); \}, (Date\.now\(\) - lastCaptureAt .+?)\);/)[1];
const constant = name => Number(source.match(new RegExp("const " + name + " = ([0-9_]+);"))[1].replaceAll("_", ""));
const idle = constant("POLL_IDLE_MS");
const view = constant("POLL_VIEW_MS");
const captureWindow = constant("VIEW_RECENT_MS");
const jsRecent = compileFunction("return " + recentExpr, ["first", "now", "lastReadAt", "POLL_IDLE_MS"]);
const jsDelay = compileFunction("return " + delayExpr, ["Date", "lastCaptureAt", "VIEW_RECENT_MS", "POLL_VIEW_MS", "POLL_IDLE_MS"]);
const numericRecent = (first, now, lastRead) => jsRecent(first, now, lastRead, idle);
const numericDelay = (now, lastCapture) => jsDelay({ now: () => now }, lastCapture, captureWindow, view, idle);

function edit(text, before, after) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, () => after);
}

function load(text) {
  return compileFunction(stripTypeScriptTypes(text) + "\nreturn createRelayBrowser(deps);",
    ["deps", "Date", "Math", "document", "setTimeout", "clearTimeout", "t", "recentPoll", "delayMs"]);
}

const original = load(source);
const splice = load(edit(edit(source, recentExpr, "recentPoll(first, now, lastReadAt)"),
  delayExpr, "delayMs(Date.now(), lastCaptureAt)"));

const tab = (id, seq, extra = {}) => ({
  id, projectKey: "project", url: "https://example.test/" + id,
  ownerSessionId: "owner", agentActive: false, agentOp: { seq }, ...extra,
});
const zero = tab("owned", 0);
const one = tab("owned", 1);
const two = tab("owned", 2);
const missed = value => ({ ...value, agentMissed: true });
const closed = id => ({ id, closed: true });
const fail = Symbol("failed reply");
const start = 20_000;
const poll = (at, tabs, extra = {}) => ({ at, tabs, ...extra });

const active = tab("active", 1, { agentActive: true });
const nextActive = tab("next-active", 1, { agentActive: true });
const unowned = tab("user", 1, { ownerSessionId: undefined });

const cases = [
  {
    name: "first poll shortcuts a would-be recent result",
    steps: [poll(1000, [one])],
    events: [], delays: [0, 2000],
  },
  ...[9999, 10000, 10001, -1].map(delta => ({
    name: "both clock windows " + delta,
    steps: [poll(start, [zero], { capture: true }), poll(start + delta, [one])],
    events: [delta <= 10000 ? missed(one) : one],
    delays: [0, 2000, delta < 10000 ? 2000 : 5000],
  })),
  {
    name: "first observation, new ownership activity, unchanged tab and close",
    steps: [
      poll(start, [zero, tab("old", 3), active]),
      poll(start + 100, [one, tab("old", 4), tab("new", 1), unowned, nextActive]),
      poll(start + 200, [two, tab("old", 4), tab("new", 1), unowned, nextActive]),
    ],
    events: [active, missed(one), tab("old", 4), missed(tab("new", 1)), unowned, nextActive, closed("active"), two],
    delays: [0, 5000, 5000, 5000],
  },
  {
    name: "late tab reply expires recency, hidden poll skips relay",
    steps: [poll(start, [zero], { capture: true }), poll(start + 500, null, { hidden: true }),
      poll(start + 1000, [one], { replyAt: start + 10001 })],
    events: [one], delays: [0, 2000, 2000, 5000],
  },
  {
    name: "failed read leaves the previous successful baseline",
    steps: [poll(start, [zero]), poll(start + 9500, fail), poll(start + 10400, [one])],
    events: [one], delays: [0, 5000, 5000, 5000],
  },
  {
    name: "failed capture still stamps before send",
    steps: [poll(start, [zero], { capture: fail }), poll(start + 2000, [one])],
    events: [missed(one)], delays: [0, 2000, 2000],
  },
  {
    name: "login refresh separates event and schedule clocks",
    login: true,
    steps: [poll(start, [zero], { capture: true, loginAt: start + 10 }),
      poll(start + 9900, [one], { loginAt: start + 10000 })],
    events: [missed(one)], delays: [0, 2000, 5000],
  },
  {
    name: "last listener leaves before tab reply",
    steps: [poll(start, [zero]), poll(start + 2000, [one], { remove: true, replyAt: start + 3000 })],
    events: [], delays: [0, 5000],
  },
];

async function simulate(factory, fixture, recent, delay) {
  const trace = [];
  const timers = new Map();
  const replies = new Map();
  let nextTimer = 0;
  let now = start - 100;
  const doc = { visibilityState: "visible" };
  const bridge = factory({
    enabled: () => true,
    login: () => fixture.login,
    fail: message => new Error(message),
    send(request) {
      trace.push(["request", request]);
      assert.ok(!replies.has(request.action), request.action);
      const deferred = Promise.withResolvers();
      replies.set(request.action, deferred);
      return deferred.promise;
    },
  }, { now() {
    trace.push(["clock", now]);
    return now;
  } }, { random: () => 0.5 }, doc, (fn, ms) => {
    const id = ++nextTimer;
    timers.set(id, fn);
    trace.push(["timer", id, ms]);
    return id;
  }, id => {
    assert.ok(timers.delete(id));
    trace.push(["clear", id]);
  }, id => id, recent, delay);

  const offTab = bridge.onTab(event => trace.push(["tab", event]));
  const offLogin = fixture.login ? bridge.onLogin(event => trace.push(["login", event])) : () => {};
  const flush = () => new Promise(resolve => setImmediate(resolve));
  function deliver(action, value) {
    const deferred = replies.get(action);
    assert.ok(deferred, action);
    replies.delete(action);
    trace.push(["reply", action, value === fail ? "fail" : value]);
    if (value === fail) deferred.reject(new Error("scripted " + action + " failure"));
    else deferred.resolve(value);
  }
  for (const step of fixture.steps) {
    now = step.at;
    doc.visibilityState = step.hidden ? "hidden" : "visible";
    if (step.capture) {
      const capture = bridge.relay.capture("owned", "version", { x: 0, y: 0, width: 320, height: 240 });
      deliver("capture", step.capture === fail ? fail : { tab: zero });
      await capture.then(() => trace.push(["capture", "ok"]), () => trace.push(["capture", "failed"]));
    }
    assert.equal(timers.size, 1, fixture.name);
    const [id, fn] = timers.entries().next().value;
    timers.delete(id);
    trace.push(["fire", id, now]);
    fn();
    if (step.remove) offTab();
    if (step.tabs !== null) {
      now = step.replyAt ?? now;
      deliver("tabs", step.tabs);
      await flush();
      if (fixture.login && replies.has("login-states")) {
        now = step.loginAt;
        deliver("login-states", [{ tabId: "owned", logins: 0, offer: null, unavailable: true }]);
        await flush();
      }
    }
  }
  offTab();
  offLogin();
  assert.equal(replies.size, 0);
  assert.equal(timers.size, 0);
  return trace;
}

const buffer = new DataView(new ArrayBuffer(8));
const replay = mode === "replay" ? JSON.parse(readFileSync(0, "utf8")) : null;
const rows = new Map();
function check(name, args, evaluate) {
  const key = [name, ...args.map(value => {
    buffer.setFloat64(0, Number(value));
    return buffer.getBigUint64(0).toString(16);
  })].join(" ");
  if (replay) {
    assert.ok(Object.hasOwn(replay, key), key);
    return Number(replay[key]);
  }
  const result = Number(evaluate(...args));
  rows.set(key, result);
  return result;
}
const recency = (...args) => check("poll_recent", args, numericRecent) === 1;
const delay = (...args) => check("poll_delay", args, numericDelay);
const values = (trace, kind) => trace.filter(entry => entry[0] === kind).map(entry => entry.at(-1));

const baseline = [];
for (const fixture of cases) {
  const trace = await simulate(original, fixture);
  assert.deepEqual(values(trace, "tab"), fixture.events, fixture.name);
  assert.deepEqual(values(trace, "timer"), fixture.delays, fixture.name);
  assert.deepEqual(await simulate(splice, fixture, recency, delay), trace, fixture.name);
  baseline.push(trace);
}
const byName = name => baseline[cases.findIndex(fixture => fixture.name === name)];
assert.deepEqual(values(byName("late tab reply expires recency, hidden poll skips relay"), "clock"),
  [start - 100, start, start, start, start + 500, start + 10001, start + 10001]);
assert.deepEqual(values(byName("last listener leaves before tab reply"), "clock"), [start - 100, start, start]);
assert.deepEqual(values(byName("login refresh separates event and schedule clocks"), "clock"),
  [start - 100, start, start, start + 10, start + 9900, start + 10000]);

if (replay) {
  console.error("ALH: replayed " + cases.length + " full relay traces");
} else {
  const swapClock = edit(edit(edit(source, "const poll = async () => {",
    "const poll = async () => { let pollAt: number | undefined;"),
  "const now = Date.now();", "const now = pollAt = Date.now();"),
  delayExpr, delayExpr.replace("Date.now()", "(pollAt ?? Date.now())"));
  const successStamp = edit(edit(source, "lastCaptureAt = Date.now();", "const captureAt = Date.now();"),
    "      note(result.tab);", "      lastCaptureAt = captureAt;\n      note(result.tab);");
  const mutants = [
    ["strict read comparison", edit(source, recentExpr, recentExpr.replace("<=", "<"))],
    ["inclusive capture comparison", edit(source, delayExpr, delayExpr.replace("<", "<="))],
    ["one sample for both clocks", swapClock],
    ["failed read advances the baseline", edit(source, "} catch { dropLogins();", "} catch { lastReadAt = Date.now(); dropLogins();")],
    ["only successful capture stamps", successStamp],
  ];
  const observable = trace => trace.filter(([kind]) => kind === "tab" || kind === "timer");
  for (const [name, text] of mutants) {
    const factory = load(text);
    const actual = await Promise.all(cases.map(fixture => simulate(factory, fixture)));
    assert.notDeepEqual(actual.map(observable), baseline.map(observable), name);
    console.error("killed " + name);
  }
  console.log(rows.size);
  const special = [NaN, Infinity, -Infinity, 0, -0, Number.MIN_VALUE, Number.MAX_VALUE,
    10000 - 2 ** -39, 10000, 10000 + 2 ** -39];
  for (const now of special) for (const at of special) {
    recency(true, now, at);
    recency(false, now, at);
    delay(now, at);
  }
  let state = Number(seed) >>> 0;
  const next = () => state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  for (let index = 0; index < 20_000; index++) {
    const at = next() / 16;
    const delta = [9999, 10000, 10001, -1, (next() % 400_001 - 200_000) / 16][index % 5];
    recency(index % 7 === 0, at + delta, at);
    delay(at + delta, at);
  }
  for (const [row, result] of rows) console.log(row, result);
}
