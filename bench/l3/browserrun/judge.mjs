import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";
import assert from "node:assert/strict";

const [root, seed, count] = process.argv.slice(2);
// The judged Lair text: path, first and last line, sha256 of those lines. Nothing runs unless every digest matches.
const RANGES = {
  consts: ["src/backend/browser-run.ts", 13, 21, "763f5237aaedf03073cd7d9fc549172dcf7945f05d0b37daa9eb3138bceea680"],
  firstLine: ["src/backend/browser-run.ts", 31, 35, "0e94ee65c659930a226d8bef942bf9bb4ad6cd4568fd88b743c3cfd45d83b617"],
  run: ["src/backend/browser-run.ts", 37, 107, "873f50d6c60bf78b2981b3c4420acbd8e2d0056729fe3930e43dc59560359aea"],
  resultText: ["src/shared/engine-text-browser-results.ts", 776, 798, "3e89845df9ffa1a63e5c17d9ccc5e84d6e014e08e3a220af72f9d85a95312555"],
  accessText: ["src/shared/engine-text-browser.ts", 34, 37, "54fa78676d1aae00b69d8d9cfdd97156490257bddd79586691eacff8e16cb248"],
  stepLimit: ["src/backend/browser-tools.ts", 41, 41, "979185f24f92608d8515f79f3976c49de6c30101afddf2681f8939ea8634d49d"],
};
const pinned = Object.fromEntries(Object.entries(RANGES).map(([name, [path, first, last, digest]]) => {
  const text = readFileSync(join(root, path), "utf8").split("\n").slice(first - 1, last).join("\n");
  assert.equal(createHash("sha256").update(text).digest("hex"), digest, path + ":" + first + "-" + last);
  return [name, text];
}));
const strip = text => stripTypeScriptTypes(text.replace(/^export /gm, ""));
const BROWSER_RUN_STEP_LIMIT = new Function(strip(pinned.stepLimit) + "\nreturn BROWSER_RUN_STEP_LIMIT;")();
const table = text => new Function(strip("const T = {\n" + text + "\n};") + "\nreturn T;")();

const browserToolShortName = name => name.replace(/^(mcp__lair_app__|lair_app__|lair_app\.)/, "");
const browserTools = () => ["open", "click", "read", "run", "wait"].map(op => ({
  name: "browser_" + op, op,
  inputSchema: { properties: op === "click" || op === "read" ? { tabId: {} } : {} },
}));
const takesTab = op => op === "click" || op === "read";
const parseBrowserArgs = (op, args) => {
  assert(!Object.hasOwn(args, "grant"));
  if (args.bad === true) return { error: "bad" };
  if (takesTab(op) && args.tabId === undefined) return { error: "tab" };
  if (args.tabId !== undefined && typeof args.tabId !== "string") return { error: "tabtype" };
  return { action: args };
};
// Result texts come from the pinned file; the argument-error texts are short stubs the harness repeats.
const engineText = (value, language) => value[language] ?? value;
const BROWSER_TOOL_TEXT = {
  errRunSteps: limit => "E:steps:" + limit,
  errRunTabId: "E:tabid",
  errRunStepShape: n => "E:shape:" + n,
  errRunToolBlocked: (n, tool) => "E:blocked:" + n + ":" + tool,
  errRunToolUnknown: (n, tool) => "E:unknown:" + n + ":" + tool,
  errRunArgsShape: n => "E:argsshape:" + n,
  errRunArgs: (n, tool, msg) => "E:args:" + n + ":" + tool + ":" + msg,
  ...table(pinned.accessText),
};
// The range runs to the end of the file, so it includes the closing line of the whole table.
const BROWSER_RESULT_TEXT = table(pinned.resultText.replace(/\n\} as const;\s*$/, ""));

const kdFirstLine = text => {
  const line = text.split("\n", 1)[0];
  if (line.length <= 200) return line;
  const prefix = line.slice(0, 200);
  return (prefix.charCodeAt(199) >= 0xd800 && prefix.charCodeAt(199) <= 0xdbff
    ? prefix.slice(0, -1) : prefix) + "…";
};

function oracle(kd) {
  const body = strip([pinned.consts, kd ? "" : pinned.firstLine, pinned.run].join("\n"));
  return new Function("BROWSER_RUN_STEP_LIMIT", "browserToolShortName", "browserTools",
    "parseBrowserArgs", "engineText", "BROWSER_TOOL_TEXT", "BROWSER_RESULT_TEXT", ...(kd ? ["firstLine"] : []),
    body + "\nreturn runBrowserSteps;")(BROWSER_RUN_STEP_LIMIT, browserToolShortName, browserTools,
      parseBrowserArgs, engineText, BROWSER_TOOL_TEXT, BROWSER_RESULT_TEXT, ...(kd ? [kdFirstLine] : []));
}

const real = oracle(false);
const adjusted = oracle(true);
const hex = s => Buffer.from(s).toString("hex") || "-";
const kind = v => v === undefined ? 0 : typeof v === "string" ? 1 : 2;
const tab = v => [kind(v), hex(typeof v === "string" ? v : "")];
// The harness maps these indexes onto the Outcome and PageAccess enums.
const outcomes = [undefined, "done", "navigated", "blocked", "stale", "timeout",
  "dialog", "needs-origin", "refused", "user", "cancelled", "needs-approval"];
const accesses = [undefined, "blocked", "challenge", "login", "rate_limited", "unknown"];
const step = (patch = {}) => ({
  shape: 1, tool: "browser_open", args: 1, ownTab: undefined, bad: false,
  body: "reply", outcome: 1, access: 0, replyTab: undefined, events: [],
  error: false, images: false, echoTab: false, ...patch,
});

async function evaluate(run, steps, batch, cancel, array) {
  const input = {
    tabId: batch,
    steps: array ? steps.map(s => s.shape === 0 ? null : s.shape === 2 ? [] : s.shape === 3 ? 42 : ({
      tool: s.tool,
      args: s.args === 0 ? null : s.args === 2 ? [] : s.args === 3 ? 42 :
        { tabId: s.ownTab, bad: s.bad, grant: "discard" },
    })) : {},
  };
  let index = 0;
  const signal = { get aborted() { return index === cancel; } };
  return run({
    language: "en",
    async call(_tool, action) {
      const s = steps[index++];
      return {
        text: s.body + (s.echoTab ? " [" + (action.tabId ?? "-") + "]" : ""),
        state: s.outcome ? { outcome: outcomes[s.outcome], pageAccess: accesses[s.access], tabId: s.replyTab,
          events: s.events } : undefined,
        isError: s.error, images: s.images ? [{}] : undefined,
      };
    },
  }, input, signal);
}

async function emit(steps, batch, cancel = -1, array = true, kind = "boundary") {
  const wire = ["case", +array, steps.length, ...tab(batch), cancel];
  for (const s of steps) {
    wire.push(s.shape, hex(s.tool), s.args, ...tab(s.ownTab), +s.bad,
      hex(s.body), s.outcome, s.access, ...tab(s.replyTab), +s.error, +s.images, +s.echoTab,
      s.events.length, ...s.events.map(hex));
  }
  const ts = await evaluate(real, steps, batch, cancel, array);
  const kd = await evaluate(adjusted, steps, batch, cancel, array);
  const changed = ts.text !== kd.text;
  assert.equal(ts.isError, kd.isError);
  assert.deepEqual(ts.images, kd.images);
  if (changed) {
    // The retained high surrogate is unpaired only in the summary.
    assert.equal(ts.text.replace(/[\ud800-\udbff](?=…)/gu, ""), kd.text);
  }
  console.log([changed ? "first-surrogate" : kind,
    [+!!kd.isError, hex(kd.text), +!!kd.images].join(" "), wire.join(" ")].join("\t"));
}

for (const n of [0, 1, 12, 13]) await emit(Array.from({ length: n }, () => step()));
await emit([step()], undefined, -1, false);
for (const batch of [undefined, "", "a".repeat(200), "a".repeat(201),
  "😀".repeat(100), "😀".repeat(100) + "한", 1]) await emit([step()], batch);
for (const position of Array.from({ length: 12 }, (_, i) => i)) {
  for (const patch of [
    { shape: 0, tool: "browser_run", args: 2, bad: true }, { shape: 2 }, { shape: 3 },
    ...["run", "handoff", "fill_login", "fill_profile", "evaluate"].map(name =>
      ({ tool: "mcp__lair_app__browser_" + name, args: 2, bad: true })),
    { tool: "", args: 2 }, { tool: "unknown", bad: true },
    { args: 2, bad: true }, { args: 3 }, { bad: true }, { ownTab: 1 },
  ]) {
    const steps = Array.from({ length: 12 }, () => step());
    steps[position] = step(patch);
    await emit(steps);
  }
}
const click = ownTab => step({ tool: "browser_click", ownTab, echoTab: true });
await emit([click()]);
await emit([click()], "batch");
await emit([step(), click()]);
await emit([step({ replyTab: "previous" }), click(), click()], "batch");
await emit([step({ replyTab: "previous" }), click(""), click("own")], "batch");
await emit([step({ replyTab: "" }), click()]);
await emit([step({ replyTab: "old" }), step(), click()]);
await emit([step({ args: 0 }), step({ tool: "lair_app.browser_wait" })]);
for (let outcome = 0; outcome < outcomes.length; outcome++) {
  await emit([step({ outcome, events: ["first"], images: true }), step({ events: ["last"] })]);
}
for (const cancel of [0, 1, 2, 3]) {
  await emit([step({ events: ["one", "two"], images: true }),
    step({ events: ["three"], error: true }), step({ events: ["four"], images: true })], "batch", cancel);
}
await emit([step({ error: true, images: true })]);
for (const body of ["", "\nnext", "crlf\r\nnext", "a".repeat(199), "a".repeat(200),
  "a".repeat(201), "한".repeat(900), "😀".repeat(100), "😀".repeat(101),
  "a".repeat(199) + "😀", "한".repeat(199) + "😀\nbody"]) {
  await emit([step({ body }), step({ body, events: ["omit"] })]);
}

// Site-access verdicts: each one on a continuing outcome in the middle and at the end, on every other outcome,
// on a one-step batch, and stopping a full batch early and late.
for (let access = 1; access < accesses.length; access++) {
  for (const outcome of [1, 2]) {
    await emit([step(), step({ outcome, access, events: ["seen"], images: true }), step({ events: ["after"] })]);
    await emit([step(), step({ outcome, access, events: ["seen"] })]);
  }
  for (let outcome = 0; outcome < outcomes.length; outcome++) {
    await emit([step({ outcome, access, events: ["seen"] }), step()]);
  }
  await emit([step({ access })]);
  for (const at of [0, 10, 11]) {
    await emit(Array.from({ length: 12 }, (_, i) => step({ access: i === at ? access : 0, events: ["e" + i] })));
  }
  await emit([step({ access }), step()], undefined, 1);
}

// Fixed text cases (LMAPWXWY-T1). A lone surrogate cannot cross into a Rust str, so it stays host-side.
const odd = [...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)), '"', "\\", "\u2028", "\u2029", "\ufeff"];
const around = text => odd.flatMap(c => [text + c, c + text]);
const fixed = (steps, batch, cancel = -1) => emit(steps, batch, cancel, true, "fixed");
for (const name of ["browser_run", "browser_handoff", "browser_fill_login", "browser_fill_profile", "browser_evaluate",
  "browser_open", "browser_click", "browser_read", "browser_wait"]) {
  for (const tool of around(name)) await fixed([step({ tool })], "batch");
}
await fixed([step({ tool: "" })]);
for (const batch of [...around("tab"), ""]) await fixed([step({ tool: "browser_click", echoTab: true })], batch);
for (const body of [...around("body"), "", "a".repeat(200), "a".repeat(201), "한".repeat(200), "한".repeat(201)]) {
  await fixed([step({ body }), step({ body })]);
}
for (const event of [...around("event"), ""]) await fixed([step({ events: [event] }), step()]);
for (const tab of [...around("t"), ""]) {
  await fixed([step({ replyTab: tab }), step({ tool: "browser_click", echoTab: true })]);
  await fixed([step({ tool: "browser_click", ownTab: tab, echoTab: true })]);
}
for (const n of [0, 1, 12, 13]) await fixed(Array.from({ length: n }, () => step({ events: [] })));

let state = Number(seed) >>> 0;
const pick = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const choose = values => values[pick(values.length)];
for (let i = 0; i < Number(count); i++) {
  const faults = pick(4) === 0;
  const steps = Array.from({ length: faults ? pick(15) : 1 + pick(12) }, () => step({
    shape: faults && pick(10) === 0 ? pick(4) : 1,
    tool: choose(faults ? ["", "browser_run", "browser_open", "browser_read", "한".repeat(105)] :
      ["browser_open", "browser_read", "lair_app__browser_wait", "browser_click"]),
    args: faults ? pick(4) : 1,
    ownTab: faults ? choose([undefined, 2, "", "own"]) : choose([undefined, "own"]),
    bad: faults && pick(5) === 0,
    body: choose(["", "ok", "한".repeat(205), "😀".repeat(101), "a".repeat(199) + "😀", "x\r\ny"]),
    outcome: pick(4) ? choose([1, 2]) : pick(outcomes.length),
    access: pick(8) ? 0 : pick(accesses.length),
    replyTab: choose([undefined, "", "next"]),
    error: pick(5) === 0, images: pick(3) === 0, echoTab: pick(2) === 0,
    events: Array.from({ length: pick(4) }, () => choose(["", "event", "사건", "line\nbreak"])),
  }));
  await emit(steps, choose(faults ? [undefined, "", 3, "batch"] : [undefined, "batch"]),
    choose([-1, -1, pick(steps.length + 1)]), !faults || pick(5) !== 0, "random");
}

const smoke = (label, wire) => console.log(["smoke", label, wire.join(" ")].join("\t"));
smoke("first_line L", ["first", hex("한😀".repeat(1200) + "\nend")]);
for (const [label, size] of [["M", 120], ["L", 2400]]) {
  const events = Array(3).fill(hex("event ".repeat(size / 12)));
  const line = [hex("browser_read"), hex("한😀".repeat(size) + "\nbody"), events.length, ...events];
  smoke("run_text " + label, ["render", hex("head"), hex("not run"), hex("last"), 12,
    ...Array(12).fill(line).flat(), 12]);
}
smoke("step_error tiny", ["step", hex("browser_click")]);
smoke("step_verdict tiny", ["verdict"]);
