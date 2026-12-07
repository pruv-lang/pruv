import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { runInNewContext } from "node:vm";

const [seed, random] = process.argv.slice(2).map(Number);
const sources = JSON.parse(readFileSync(0, "utf8"));
// Pinned at 03f76602a. Each cut stores the first eight SHA-256 bytes of
// each UTF-8 line, in order, so the judge can check a detached Lair copy.
const cutDigests = new Map([
  ["shared-request-budget.ts:23-23",
    "WjxPUqhD9yg="],
  ["request-budget.ts:62-64",
    "T1iUnSH3QnBNbcAAAOwkAlLyaHV9sIaQ"],
  ["request-budget.ts:145-154",
    "xW9jdYDtfoLTSiV+KiaQgNELNqp0pZvP47DEQpj8HBQ3LEVxudxDzj9LtcuM8ExX0Qs2qnSlm8/jsMRCmPwcFOef" +
    "naJtH8mbZk/Mc5bJBdA="],
  ["request-budget.ts:162-167",
    "kWI1tpxU2bXrpHEMxxSjFB35j3pKtKUPKSZvbanCJjLjsMRCmPwcFGk/bBV7ONDQ"],
  ["request-budget.ts:170-185",
    "WyQb0EVc/+0GfCDsHORSComQ3+MCe8tBc32xZsea6Y7jsMRCmPwcFMIdOJTyH+jK7Iv4O/UVy0NxI+HaVAF4GXN9" +
    "sWbHmumO47DEQpj8HBQorv2Azs5t9vs5KB/8pqnP972MDzvGJgn4HVolbXP46033PW96/A+Mc32xZsea6Y4="],
  ["request-budget.ts:191-242",
    "DEN22gDcGYv3vYwPO8YmCXxwuyOuCpjHEQLVBP2awWK6ma0C+ditbNWwVLBDZLlEmWr0GBjS0BHV3H++sKv7nZeQ" +
    "imdcnlN5HT0icvZ0wIMo2Gd4YV9q9BKe8qApFsh0c32xZsea6Y7jsMRCmPwcFLQZl1NutY1f3qhDWiu/2rXE9JRt" +
    "FBARkvkSeczsduKAApq04nPgAof1SCpbHFZIv29MQgtayoyBKUrp7zoWUBOGWR7BIYd25bIb0RK97BDT+t0ek6IB" +
    "mejESlyKCFhpA4WCExZ48fdbAkmmMD9A1Ji7oKmw0sqJkO3pvv29h6jO3Gc/zNMacUWPF+dj/IhI+SUdcOxLXA4h" +
    "WY7tM+/7PytzfbFmx5rpjuOwxEKY/BwUY3bVBskxaepVp2evtueNBfGkC3kXCBQm4B+QIxfWfol8qjUWQwOFIOZP" +
    "r1TUEek9JR1w7EtcDiFmVVwNNw5753N9sWbHmumO47DEQpj8HBQO+sWzeFI5AXTSWvHtuNuYiEazd1TYnp2ME7FW" +
    "TiqJpm5KKETi4LGec32xZsea6Y4="],
  ["request-budget.ts:248-278",
    "5fEr0PY0dufxpAt5FwgUJmcNtXBReuvJ0pZCRaaR0xmHtnSAe3mA8lytsjOp2adB32bsPilQqP9Kya+FlJpuJdBW" +
    "05pB3MlD9h9bvDef00ko2Gd4YV9q9KDHYGllWpFremqaveE2tPV6ETyewPfOtXN9sWbHmumO47DEQpj8HBQPPdKa" +
    "/B08X/GkC3kXCBQm1FrrJBzBgtVzfbFmx5rpjuOwxEKY/BwUFSc5liYwFglQ7AGUhR4SQs62O/+GCeO6pB82alDW" +
    "k4F/huLN/lFGqDoRlQ3inlpz8aQLeRcIFCZ/mv/FGvgQbHN9sWbHmumO47DEQpj8HBQ="],
  ["request-budget.ts:312-378",
    "PUWNmRg8/+/xpAt5FwgUJlxJkSAL5UR3sdYbGcApz6FrX0czD6QAtIp89WAhbMQ3oDyBYpKTiamcli7PGZ1QqgEw" +
    "7BgjyTxq4OUAjoP5bNIo2Gd4YV9q9I17VSiqwIjiz0DWvSUJIyNzfbFmx5rpjuOwxEKY/BwUg+xiJBp+Oyqc4E2s" +
    "axW9SnL1gQiFZyjSUa6FM4EBPhZzfbFmx5rpjuOwxEKY/BwU8ScB0K1zkNf3IGaxXFTFv30qAw7XR/9secIz3FV0" +
    "q/VQ+Oq2cx7zMuDlAI6D+WzSKNhneGFfavSYOoo0mcz3LKNi4NIz/EELc32xZsea6Y7jsMRCmPwcFIpLYWAW+aF1" +
    "8aQLeRcIFCZcSZEgC+VEdyt17yd/TPXclIlKjh+J/Q9P1+O0PLfGUu8U4HauKBId2WYzWc7oMSHh8CCjyGuj9bTX" +
    "74lAZut8qpxaAIQCAOXg5QCOg/ls0ijYZ3hhX2r0k9pTkMLVCxlzfbFmx5rpjuOwxEKY/BwU4+bwmSK7XUAornh0" +
    "VCDc53xghOr9fUhUbjVACndRgggtSPmfk59N2fTKnCTMFlzjxgeaXP40fbC33O82CHp39B3RSu1nvJp8ZIC0OGAX" +
    "azFFSx8RZi8JwvgwdaoF8JfIc32xZsea6Y7jsMRCmPwcFEwPt0reLtxbthn9LC6bt+6x3m/UosqzjhnYKx2vkU2C" +
    "c32xZsea6Y4="],
  ["request-budget.ts:381-518",
    "3jixfPkP50A4VqyGAkRKDPGkC3kXCBQmuzuuoZeUR4vvFOB2rigSHSPlxQef9iz3InOEj8e02zd9zD51rD2dOtKe" +
    "oUlNOTqHEBZLDBlZx3SUB6TelZ9rZ/cEA1O9AHIPHJhk7IBlhFPXaI2puDeRqSUdcOxLXA4hi4fAsw2modxzfbFm" +
    "x5rpjuOwxEKY/BwUQLAsmKMCW5nokgn9LMvkn/e9jA87xiYJ7wNQx0wN82XKWc5g+f5h7T1um8TSrbLcNaHYv8lL" +
    "myIlHXDsS1wOIWZVXA03Dnvnc32xZsea6Y7jsMRCmPwcFOJ6h/EzKTMJu7dDXH+50urpr2Et2cS8o1UuhzGsb3R/" +
    "qIStiAQrOj7xpAt5FwgUJreAsHEtnw//XEmRIAvlRHdFDgVZZ/nE1hv2fh+N0xfRF2CDffDIk+B5eB4cBKa+AN/k" +
    "pZsXePmvZ6AezN5AZ4V9KBdOCGS+phZYfAT4gJc5KNhneGFfavTW3D3Ohu/LnQKatOJz4AKHVmR4NISwo02dstAv" +
    "VwyUzU/hQWq6QHuSsHmRG8LA54yaOwai8N5lLBfRyP8ir8+1yOssRX6KizMHl1BZ5T3vFSjYZ3hhX2r0zQ9B2Ng9" +
    "rsrDisXuXdanN9RSFkUbGlo8ATDsGCPJPGpdqER8n2ktfSjYZ3hhX2r0JR1w7EtcDiFmVVwNNw5753N9sWbHmumO" +
    "47DEQpj8HBSC/oZWrZtp61989qn9O79RVYQxxbFL/Vl2ydONz6G7gVGauXAeSo5yxOeGP3f33M+14MT5lxc+5HuW" +
    "22clz3OeKas1JzHvGsjltgLZmTVHL0S/sAuJHTFj7qYtyHbkcX/2H1u8N5/TSTTKhHW4VogQiNrOov1yH+c7FEkD" +
    "fgrI130oF04IZL6mAwgmpYH21YkGFW1LKqRVgTctWOvBYq5ISf1ITL4jTJ+Ar9Hl2GeZVkafnR0to2ZrKNhneGFf" +
    "avShh51YILafRwCRoSpLaboE12iNqbg3kaklHXDsS1wOIXoRPJ7A9861c32xZsea6Y7jsMRCmPwcFCu3mnUEdl0I" +
    "/4K1C9WS4nQw9vGLpiFU5ThWrIYCREoM8aQLeRcIFCbihQ7wAOsvIFaLG4RLwp622kN90yph6Uiy723xmhogEE3Q" +
    "2bf6mXucv1fZEjVO0LE3l92MDPXcwh7hpR22yspBP/q9XE7fQBv3NROdPfV0u52e9Ot38QwVKNhneGFfavSYHVDE" +
    "uAF1Lbyx+HdKHBzEjknNcOg35tJ06OdGIPfEIijYZ3hhX2r0hQ69ul3w85v0H+AY9+q6LzQJmUpdlm7fKNhneGFf" +
    "avQdTlDkmx8Oipin9u0Lms0f4hSmdOTzwNso2Gd4YV9q9NfAD8SOcG8FbBD1tytz7njXaI2puDeRqSUdcOxLXA4h" +
    "VnTy8yw7rzVzfbFmx5rpjuOwxEKY/BwUniwDpJ08cE9QaCZqnHMq7XN9sWbHmumO"],
]);
function cut(file, first, last) {
  const lines = sources[file].split("\n").slice(first - 1, last);
  const expected = Buffer.from(cutDigests.get(file + ":" + first + "-" + last), "base64");
  assert.equal(lines.length, last - first + 1);
  assert.equal(expected.length, lines.length * 8);
  lines.forEach((line, i) => {
    const actual = createHash("sha256").update(line).digest().subarray(0, 8);
    assert.deepEqual(actual, expected.subarray(i * 8, (i + 1) * 8), file + ":" + (first + i));
  });
  return lines.join("\n");
}

const cutBackend = (a, b) => cut("request-budget.ts", a, b);
const countKeys = cut("shared-request-budget.ts", 23, 23);
const template = [
  countKeys, cutBackend(62, 64), cutBackend(145, 154), cutBackend(162, 167),
  cutBackend(170, 185), cutBackend(191, 242), cutBackend(248, 278),
  cutBackend(312, 378), cutBackend(381, 518), "}",
  "globalThis.oracle = { RequestBudgets, BUDGET_COUNT_KEYS };",
].join("\n");
const errors = { missing: "Missing", deliverable: "Deliverable", done: "DoneLines", targets: "TargetsBad", verify: "VerifyBad", conflicts: "Conflicts", state: "StateBad" };
let timer;
const context = {
  WORK_CARD_VERIFY_STATUSES: ["planned", "done", "skipped"],
  WORK_CARD_STATES: ["working", "done", "waiting-user", "blocked"],
  BUDGET_TEXT: { card: errors },
  engineText: value => value,
  randomUUID: () => "new",
  clearTimeout: () => { timer = undefined; },
  setTimeout: (_callback, delay) => { timer = delay; return {}; },
};
runInNewContext(stripTypeScriptTypes(template.replace(/^export /gm, "").replace("constructor(private readonly deps: RequestBudgetDeps) {}", "constructor(deps) { this.deps = deps; }"), { mode: "strip" }), context);
const { RequestBudgets, BUDGET_COUNT_KEYS: counts } = context.oracle;
const limitsKeys = ["timeMinutes", ...counts];
const usageKeys = ["activeMs", ...counts, "tools", "failures", "retries"];
const vector = (keys, obj) => keys.map(key => obj[key]);
const record = (keys, values) => Object.fromEntries(keys.map((key, i) => [key, values[i]]));
const states = ["open", "halted", "closed"];
const origins = ["user", "schedule", "direct", "release"];
const sizes = [1, 2, 4, 8, "unlimited"];
const ref = { sessionId: "session", budgetId: "old" };
const limits = record(limitsKeys, [2, 4, 6, 8, 10]);
const unit = { ...limits, defaultUnlimited: false };
const emptyUsed = record(usageKeys, usageKeys.map(() => 0));
const plain = value => value === undefined ? [0] : [1, value];
const hex = text => "x" + Buffer.from(text).toString("hex");
const text = value => typeof value === "string" ? [1, hex(value)] : [0];
const rows = (list, encode) => [list.length, ...list.flatMap(encode)];
const flag = Number;
const cases = [];
function emit(label, args, ...expected) {
  cases.push({ label, input: args.flat(Infinity).join(" "), expected: expected.flat(Infinity).map(String).join(" ") });
}
function setup({ state = "open", found = true, unlimited = false, caps = limits, config = unit, usage = emptyUsed,
                 reason, now = 10000, since, waiting = [], quiet = true, quietEnd = false, card = false } = {}) {
  timer = undefined;
  const events = [];
  const session = { id: ref.sessionId, budget: found ? {
    id: ref.budgetId, state, unlimited, limits: { ...caps }, used: { ...usage },
    halt: reason ? { reason } : undefined, ended: quietEnd ? { how: "quiet" } : undefined, card: card ? {} : undefined,
  } : undefined };
  const deps = new Proxy({
    now: () => now, unit: () => config, findSession: () => session, isQuiet: () => quiet,
    runningDelegationIds: () => [], releaseHeld: () => false,
    carryHeld: () => events.push("carry"), save: () => {},
  }, { get: (obj, key) => obj[key] ?? (() => {}) });
  const machine = new RequestBudgets(deps);
  const clock = { sessionId: session.id, since, runs: new Map(waiting.map((w, i) => [String(i), { waiting: w }])) };
  machine.clocks.set(ref.budgetId, clock);
  return { machine, session, clock, events, budget: session.budget };
}

function charge(state, unlimited, usage, what, reason) {
  const { machine, budget } = setup({ state, unlimited, usage, reason });
  const result = machine.charge(ref, what);
  const verdict = result.ok ? "Pass" : "Refuse(" + result.reason[0].toUpperCase() + result.reason.slice(1) + ")";
  emit("charge", ["charge", state, flag(unlimited), vector(limitsKeys, limits), vector(usageKeys, usage),
    plain(reason), counts.map(k => what[k] ?? 0), what.retries ?? 0], verdict, vector(usageKeys, budget.used));
}
function clock(state, since, waiting) {
  const { machine, clock } = setup({ state, since, waiting });
  machine.refresh(ref);
  const verdict = clock.since === since ? "Keep" : clock.since === undefined ? "Settle" : "Begin";
  emit("refresh", ["clock", state, plain(since), rows(waiting, (w) => [hex("run"), flag(w)])], verdict);
}
function arm(unlimited, timeMinutes, activeMs) {
  const { machine, budget, clock } = setup({ unlimited, caps: { ...limits, timeMinutes }, usage: { ...emptyUsed, activeMs } });
  let fire = false;
  machine.fire = () => { fire = true; };
  machine.arm(ref, budget, clock);
  emit("arm", ["arm", flag(unlimited), timeMinutes, activeMs], fire ? "FireNow" : timer === undefined ? "NoTimer" : "Wait(" + timer + ")");
}
function fire(state, unlimited, activeMs, timeMinutes, count) {
  const { machine, budget, clock } = setup({ state, unlimited, caps: { ...limits, timeMinutes },
    usage: { ...emptyUsed, activeMs }, waiting: Array(count).fill(false) });
  machine.fire(ref);
  emit("fire", ["fire", state, flag(unlimited), activeMs, timeMinutes, count],
    clock.since !== undefined ? "Rearm" : state === "open" && budget.state === "halted" ? "Halt" : "Ignore");
}
function settle(now, since) {
  const { machine, budget } = setup({ now, since });
  emit("settle", ["settle", now, plain(since)], machine.settle(budget, ref.sessionId));
}
function open(config, size) {
  const { machine, session } = setup({ found: false, config });
  machine.open(session, "user", size);
  emit("open", ["open", vector(limitsKeys, config), flag(config.defaultUnlimited), plain(size)],
    Boolean(session.budget.unlimited), vector(limitsKeys, session.budget.limits));
}
function raise(state, unlimited, caps, size, since) {
  const { machine, budget } = setup({ state, unlimited, caps, since });
  let resettle = false;
  const actualSettle = machine.settle.bind(machine);
  machine.settle = (...args) => { resettle = true; return actualSettle(...args); };
  const changed = machine.raise(ref, size);
  emit("raise", ["raise", state, flag(unlimited), vector(limitsKeys, caps), vector(limitsKeys, unit), 0, size, plain(since)],
    changed, resettle, vector(limitsKeys, budget.limits));
}
function decide(state, extend, size) {
  const { machine, budget } = setup({ state, found: state !== undefined });
  const result = machine.decide(ref.sessionId, ref.budgetId, extend ? "extend" : "end", size);
  const verdict = result.ok ? (extend ? "Extended" : "Ended") : result.code === "not-found" ? "NotFound" : "NotHalted";
  emit("decide", ["decide", plain(state), flag(extend), vector(limitsKeys, limits), vector(limitsKeys, unit), 0, plain(size)],
    verdict, vector(limitsKeys, budget?.limits ?? limits));
}
function entry(state, origin, quietEnd, runCount, quiet, card) {
  const make = () => setup({ state, found: state !== undefined, quietEnd, card, quiet, waiting: Array(runCount).fill(false) });
  const { machine, session, events } = make();
  const attached = machine.attach(session, origin);
  const replacement = make();
  const replaced = replacement.machine.replaceForUserMessage(replacement.session, undefined, origin);
  const h = make();
  h.machine.halt(ref, "time");
  const close = make();
  const cardCheck = make();
  emit("entry", ["entry", plain(state), origin, flag(quietEnd), runCount, flag(quiet), flag(card)],
    cardCheck.machine.isHalted(ref), attached.budgetId === "old" ? "Reuse" : "OpenNew",
    replaced.budgetId === "old" ? "Attach" : state !== "halted" ? "OpenNew" : replacement.events.includes("carry") ? "ReplaceAndCarry" : "Replace",
    make().machine.reopen(ref), state === "open" && h.budget.state === "halted",
    close.machine.maybeClose(close.session), cardCheck.machine.hasCard(ref));
}
function close(how, now) {
  const { machine, budget } = setup({ now });
  machine.close(budget, ref.sessionId, how);
  emit("close", ["close", how, now], states.indexOf(budget.state),
    ["quiet", "user-end", "user-message"].indexOf(budget.ended.how), Date.parse(budget.ended.at));
}
function note(found, seen, usage = emptyUsed) {
  const { machine, budget } = setup({ found, usage });
  if (seen) machine.toolSeen.set("turn", new Set(["activity"]));
  machine.noteFailure(ref);
  machine.noteTool(ref, "turn", "activity");
  emit("note", ["note", vector(usageKeys, usage), flag(found), flag(seen)], vector(usageKeys, budget?.used ?? usage));
}
const goodCard = {
  deliverable: "\uFEFF 결과 😀 \u3000", done: [" one ", "\u00a0두 번째\u2029"],
  targets: { confirmed: 0, candidate: 2, unknown: 3, note: " note " },
  verify: [{ label: " abc ", status: "done" }, { label: "👍 ", status: "planned" }],
  conflicts: [" conflict "], state: "working",
};
function card(card, state = "open", found = true) {
  const { machine, budget } = setup({ state, found });
  const result = machine.setCard(ref, card);
  const t = card.targets;
  const count = k => Number.isSafeInteger(t?.[k]) ? t[k] : -1;
  const done = Array.isArray(card.done) ? card.done : [];
  const verify = card.verify === undefined ? [] : Array.isArray(card.verify) ? card.verify : [{ label: "", status: undefined }];
  const conflicts = card.conflicts === undefined ? [] : Array.isArray(card.conflicts) ? card.conflicts : [""];
  emit("card", ["card", flag(found && state !== "closed"), text(card.deliverable),
    rows(done, v => hex(typeof v === "string" ? v : "")),
    flag(t !== undefined), count("confirmed"), count("candidate"), count("unknown"),
    t?.note !== undefined && typeof t.note !== "string" ? text("x".repeat(301)) : text(t?.note),
    rows(verify, v => [hex(typeof v?.label === "string" ? v.label : ""), text(v?.status)]),
    rows(conflicts, v => hex(typeof v === "string" ? v : "")),
    card.state !== undefined && typeof card.state !== "string" ? text("") : text(card.state)],
    result.ok ? ["Fine", [budget.card.deliverable, ...budget.card.done, ...(budget.card.verify ?? []).map(v => v.label),
      ...(budget.card.conflicts ?? [])].map(hex)] : result.error);
}

for (const s of [undefined, ...states]) {
  for (const o of origins) for (const bit of [false, true]) entry(s, o, bit, Number(!bit), bit, bit);
  for (const size of [undefined, ...sizes]) for (const extend of [false, true]) decide(s, extend, size);
}
for (const s of states) for (const u of [false, true]) {
  for (const r of [undefined, "time"]) charge(s, u, emptyUsed, { delegations: 5, commands: 7, retries: 3 }, r);
  for (const k of counts) for (const delta of [0, 1]) charge(s, u, emptyUsed, { [k]: limits[k] + delta, retries: 1 });
  for (const size of sizes) for (const since of [undefined, 2]) {
    raise(s, u, limits, size, since);
    raise(s, u, record(limitsKeys, [16, 100, 100, 8, 60]), size, since);
  }
  for (const ms of [119999, 120000, 120001]) for (const n of [0, 1]) fire(s, u, ms, 2, n);
}
for (const bit of [false, true]) {
  for (const size of [undefined, ...sizes]) open({ ...unit, defaultUnlimited: bit }, size);
  for (const ms of [119999, 120000, 120001]) arm(bit, 2, ms);
  for (const seen of [false, true]) note(bit, seen);
}
for (let n = 0; n <= 64; n++) for (const since of [undefined, 0]) {
  clock("open", since, Array(n).fill(true));
  clock("open", since, Array.from({ length: n }, (_, i) => i !== n - 1));
}
for (const s of ["closed", "halted"]) clock(s, 0, [false]);
for (const now of [3, 4, 5, 1_800_000_000_000]) for (const since of [undefined, 4]) settle(now, since);
for (const how of ["quiet", "user-end", "user-message"]) close(how, 1_800_000_000_000);
card(goodCard);
card(goodCard, "closed");
card({}, "open", false);
for (const patch of [
  { deliverable: undefined, done: [] }, { deliverable: "\uFEFF " }, { deliverable: "a".repeat(301) },
  { deliverable: "😀".repeat(151) }, { deliverable: "😀".repeat(150) + "\u00a0" },
  { deliverable: "한".repeat(300) }, { deliverable: "\u0085" }, { done: [] }, { done: Array(6).fill("x") }, { done: [" "] },
  { targets: null, verify: null }, { targets: { confirmed: 0.5, candidate: 1, unknown: 2 } },
  { targets: { ...goodCard.targets, candidate: -1 } }, { targets: { ...goodCard.targets, unknown: -1 } },
  { targets: { ...goodCard.targets, note: " ".repeat(301) } }, { targets: { ...goodCard.targets, note: "😀".repeat(150) } },
  { verify: null }, { verify: Array(6).fill(goodCard.verify[0]) }, { verify: [null] },
  { verify: [{ label: "x", status: "unknown" }], conflicts: [" "] }, { verify: [{ label: "x" }] },
  { verify: [{ label: " ", status: "done" }] }, { conflicts: null }, { conflicts: [" "] },
  { conflicts: Array(6).fill("x") }, { state: "unknown" }, { state: false },
  { done: Array(5).fill(" x "), verify: Array(5).fill(goodCard.verify[0]), conflicts: Array(5).fill(" conflict ") },
  { targets: undefined, verify: undefined, conflicts: undefined, state: undefined },
]) card({ ...goodCard, ...patch });

let rng = seed >>> 0;
function pick(n) {
  rng = (Math.imul(1664525, rng) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
for (let i = 0; i < random; i++) {
  const state = states[pick(states.length)], unlimited = Boolean(pick(2));
  const usage = record(usageKeys, usageKeys.map(() => pick(25)));
  const what = record([...counts, "retries"], Array.from({ length: 5 }, () => pick(10) - 2));
  const since = pick(2) ? pick(9999) : undefined;
  const size = sizes[pick(sizes.length)];
  charge(state, unlimited, usage, what);
  clock(state, since, Array.from({ length: pick(65) }, () => Boolean(pick(2))));
  raise(state, unlimited, record(limitsKeys, limitsKeys.map(() => pick(50))), size, since);
  decide([undefined, ...states][pick(4)], Boolean(pick(2)), size);
  card({ ...goodCard, deliverable: ["\u2000한😀\u202f", "😀".repeat(pick(156)), "a".repeat(pick(315)), " "][pick(4)] },
    state, Boolean(pick(3)));
  settle(pick(15000), since);
  note(Boolean(pick(2)), Boolean(pick(2)), usage);
}

console.log(JSON.stringify(cases));

