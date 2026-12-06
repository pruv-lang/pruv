import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const [sourcePath, seed, count] = process.argv.slice(2);
const pinned = [
  "const BLOCKED: ReadonlySet<string> = new Set(['browser_run', 'browser_handoff', 'browser_fill_login', 'browser_fill_profile', 'browser_evaluate']);",
  "/** 다음 단계로 이어 가는 결과. 나머지(확인 창·막힘·오래된 ref·취소·시간 초과·사람 차례·승인 필요·거절)와 구조 결과가 없는 답은 멈춘다. */",
  "const CONTINUE: ReadonlySet<BrowserOutcome> = new Set(['done', 'navigated']);",
  "/** 단계 줄에 싣는 결과 첫 줄 길이 */",
  "const LINE_MAX = 200;",
  "/** 앞 단계 결과에서 탭 번호를 받을 단계를 미리 검사할 때만 쓰는 자리 표시 값(실행에는 쓰지 않는다) */",
  "const TAB_PLACEHOLDER = 'pending-tab';",
  "function firstLine(text: string): string {",
  "  const line = text.split('\\n', 1)[0] ?? '';",
  "  return line.length > LINE_MAX ? `${line.slice(0, LINE_MAX)}…` : line;",
  "}",
  "",
  "export async function runBrowserSteps(deps: BrowserRunDeps, input: Record<string, unknown>, signal: AbortSignal): Promise<{ text: string; isError?: boolean; images?: Array<{ data: string; mimeType: string }> }> {",
  "  const E = BROWSER_TOOL_TEXT;",
  "  const R = BROWSER_RESULT_TEXT;",
  "  const language = deps.language;",
  "  const refuse = (text: string) => ({ text, isError: true });",
  "  const list = input.steps;",
  "  if (!Array.isArray(list) || list.length < 1 || list.length > BROWSER_RUN_STEP_LIMIT) return refuse(engineText(E.errRunSteps, language)(BROWSER_RUN_STEP_LIMIT));",
  "  const batchTab = typeof input.tabId === 'string' ? input.tabId : undefined;",
  "  if (input.tabId !== undefined && (!batchTab || batchTab.length > 200)) return refuse(engineText(E.errRunTabId, language));",
  "  const specs = new Map(browserTools(language).map(spec => [spec.name, spec]));",
  "  const steps: RunStep[] = [];",
  "  for (const [index, raw] of list.entries()) {",
  "    const n = index + 1;",
  "    if (raw === null || typeof raw !== 'object' || Array.isArray(raw)) return refuse(engineText(E.errRunStepShape, language)(n));",
  "    const entry = raw as Record<string, unknown>;",
  "    const tool = typeof entry.tool === 'string' ? browserToolShortName(entry.tool.slice(0, 100)) : '';",
  "    if (BLOCKED.has(tool)) return refuse(engineText(E.errRunToolBlocked, language)(n, tool));",
  "    const spec = specs.get(tool);",
  "    if (!spec || spec.op === 'run') return refuse(engineText(E.errRunToolUnknown, language)(n, tool));",
  "    const given = entry.args ?? {};",
  "    if (given === null || typeof given !== 'object' || Array.isArray(given)) return refuse(engineText(E.errRunArgsShape, language)(n));",
  "    // grant 는 사람 승인 뒤 백엔드만 붙인다. 모델이 준 값은 버린다.",
  "    const args: Record<string, unknown> = { ...(given as Record<string, unknown>) };",
  "    delete args.grant;",
  "    const takesTab = Object.hasOwn((spec.inputSchema.properties ?? {}) as Record<string, unknown>, 'tabId');",
  "    // 첫 단계 뒤는 앞 단계 결과가 탭 번호를 줄 수 있어 자리 표시 값으로 모양만 본다. 실제 탭 번호는 실행 때 다시 검사한다.",
  "    const probe = takesTab && args.tabId === undefined && (batchTab !== undefined || index > 0) ? { ...args, tabId: batchTab ?? TAB_PLACEHOLDER } : args;",
  "    const parsed = parseBrowserArgs(spec.op, probe, language);",
  "    if ('error' in parsed) return refuse(engineText(E.errRunArgs, language)(n, tool, parsed.error));",
  "    steps.push({ tool, op: spec.op, args, takesTab });",
  "  }",
  "  const lines: string[] = [];",
  "  const stepEvents: string[][] = [];",
  "  let last: { n: number; tool: string; reply: BrowserCallReply } | undefined;",
  "  let previousTab: string | undefined;",
  "  let halted = false;",
  "  let cancelled = false;",
  "  for (const [index, step] of steps.entries()) {",
  "    const n = index + 1;",
  "    if (signal.aborted) { cancelled = true; break; }",
  "    // 단계에 탭 번호가 없으면 바로 앞 단계 결과의 탭, 그것도 없으면 묶음 탭.",
  "    const tabId = step.args.tabId === undefined ? previousTab ?? batchTab : undefined;",
  "    const args = step.takesTab && tabId !== undefined ? { ...step.args, tabId } : step.args;",
  "    const parsed = step.op === 'run' ? undefined : parseBrowserArgs(step.op, args, language);",
  "    const reply: BrowserCallReply = !parsed ? refuse(engineText(E.errRunToolUnknown, language)(n, step.tool))",
  "      : 'error' in parsed ? refuse(parsed.error) : await deps.call(step.tool, parsed.action, signal);",
  "    lines.push(`${n}. ${step.tool}: ${firstLine(reply.text)}`);",
  "    stepEvents.push((reply.state?.events ?? []).map(event => `   ${event}`));",
  "    last = { n, tool: step.tool, reply };",
  "    previousTab = reply.state?.tabId;",
  "    // 멈춤은 구조 결과로만 본다(사람용 글을 비교하지 않는다). 구조 결과가 없으면 동작 결과를 모르는 것이라 멈춘다.",
  "    if (!reply.state || !CONTINUE.has(reply.state.outcome)) { halted = true; break; }",
  "  }",
  "  const ran = last?.n ?? 0;",
  "  const left = steps.length - ran;",
  "  // 사건 줄은 반복이 끝난 뒤 붙인다. 실제로 본문을 쓰는 마지막 실행 단계의 것은 본문에 이미 있어 그 단계만 뺀다.",
  "  const summaries = lines.splice(0);",
  "  for (const [index, summary] of summaries.entries()) lines.push(summary, ...(index < ran - 1 ? stepEvents[index] ?? [] : []));",
  "  for (const [index, step] of steps.entries()) if (index >= ran) lines.push(`${index + 1}. ${step.tool}: ${engineText(R.runNotRun, language)}`);",
  "  const head = cancelled ? engineText(R.runCancelled, language)(ran, left)",
  "    : halted ? engineText(R.runStopped, language)(ran, left) : engineText(R.runDone, language)(steps.length);",
  "  if (!last) return refuse([head, ...lines].join('\\n'));",
  "  // 본문은 마지막으로 실행된 단계만 통째로 싣는다(ref 가 든 읽기 본문을 합친 뒤 자르면 ref 가 어긋난다). 그림도 그 단계 것만.",
  "  const text = [head, ...lines, '', engineText(R.runLastBody, language)(last.n, last.tool), last.reply.text].join('\\n');",
  "  const failed = cancelled || halted || last.reply.isError === true;",
  "  return { text, ...(failed ? { isError: true } : {}), ...(last.reply.images ? { images: last.reply.images } : {}) };",
  "}"
];

const source = readFileSync(sourcePath, "utf8").split("\n");
const lines = (first, last) => source.slice(first - 1, last);
const excerpts = [...lines(13, 19), ...lines(29, 33), ...lines(35, 102)];
for (const [i, line] of pinned.entries()) {
  assert.equal(excerpts[i], line, "Lair 8bd72631 excerpt line " + (i + 1));
}

const BROWSER_RUN_STEP_LIMIT = 12;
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
const engineText = value => value;
const BROWSER_TOOL_TEXT = {
  errRunSteps: limit => "E:steps:" + limit,
  errRunTabId: "E:tabid",
  errRunStepShape: n => "E:shape:" + n,
  errRunToolBlocked: (n, tool) => "E:blocked:" + n + ":" + tool,
  errRunToolUnknown: (n, tool) => "E:unknown:" + n + ":" + tool,
  errRunArgsShape: n => "E:argsshape:" + n,
  errRunArgs: (n, tool, msg) => "E:args:" + n + ":" + tool + ":" + msg,
};
const BROWSER_RESULT_TEXT = {
  runDone: n => "browser_run: ran all " + n + " steps.",
  runStopped: (ran, left) => "browser_run: stopped at step " + ran +
    (left ? "; the remaining " + left + " steps were not run" : "") +
    ". The stopped step was not retried; check the result before continuing.",
  runCancelled: (ran, left) => "browser_run: the call was cancelled, so it stopped after step " +
    ran + ". The remaining " + left + " steps were not run.",
  runNotRun: "not run",
  runLastBody: (n, tool) => "[Full result of step " + n + " " + tool + "]",
};

const kdFirstLine = text => {
  const line = text.split("\n", 1)[0];
  if (line.length <= 200) return line;
  const prefix = line.slice(0, 200);
  return (prefix.charCodeAt(199) >= 0xd800 && prefix.charCodeAt(199) <= 0xdbff
    ? prefix.slice(0, -1) : prefix) + "…";
};

function oracle(kd) {
  // Keep the logic from the pinned file. Strip its TypeScript-only syntax.
  const body = [...lines(13, 19), ...(kd ? [] : lines(29, 33)), ...lines(35, 102)].join("\n")
    .replace(/: ReadonlySet<(string|BrowserOutcome)>/g, "")
    .replace("firstLine(text: string): string", "firstLine(text)")
    .replace(/^export async function runBrowserSteps.*$/m, "async function runBrowserSteps(deps, input, signal) {")
    .replace("(text: string)", "(text)")
    .replace(/: RunStep\[\]|: BrowserCallReply| as Record<string, unknown>/g, "")
    .replace(/: Record<string, unknown>|: string\[\](\[\])?/g, "")
    .replace(/let last: .*;/, "let last;")
    .replace("let previousTab: string | undefined;", "let previousTab;");
  return new Function("BROWSER_RUN_STEP_LIMIT", "browserToolShortName", "browserTools",
    "parseBrowserArgs", "engineText", "BROWSER_TOOL_TEXT", "BROWSER_RESULT_TEXT", "firstLine",
    body + "\nreturn runBrowserSteps;")(BROWSER_RUN_STEP_LIMIT, browserToolShortName, browserTools,
      parseBrowserArgs, engineText, BROWSER_TOOL_TEXT, BROWSER_RESULT_TEXT, kd ? kdFirstLine : undefined);
}

const real = oracle(false);
const adjusted = oracle(true);
const hex = s => Buffer.from(s).toString("hex") || "-";
const kind = v => v === undefined ? 0 : typeof v === "string" ? 1 : 2;
const tab = v => [kind(v), hex(typeof v === "string" ? v : "")];
const outcomes = [undefined, "done", "navigated", "blocked", "stale", "timeout"];
const step = (patch = {}) => ({
  shape: 1, tool: "browser_open", args: 1, ownTab: undefined, bad: false,
  body: "reply", outcome: 1, replyTab: undefined, events: [],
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
        state: s.outcome ? { outcome: outcomes[s.outcome], tabId: s.replyTab, events: s.events } : undefined,
        isError: s.error, images: s.images ? [{}] : undefined,
      };
    },
  }, input, signal);
}

async function emit(steps, batch, cancel = -1, array = true, boundary = true) {
  const wire = ["case", +array, steps.length, ...tab(batch), cancel];
  for (const s of steps) {
    wire.push(s.shape, hex(s.tool), s.args, ...tab(s.ownTab), +s.bad,
      hex(s.body), s.outcome, ...tab(s.replyTab), +s.error, +s.images, +s.echoTab,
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
  console.log([changed ? "first-surrogate" : boundary ? "boundary" : "random",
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
    replyTab: choose([undefined, "", "next"]),
    error: pick(5) === 0, images: pick(3) === 0, echoTab: pick(2) === 0,
    events: Array.from({ length: pick(4) }, () => choose(["", "event", "사건", "line\nbreak"])),
  }));
  await emit(steps, choose(faults ? [undefined, "", 3, "batch"] : [undefined, "batch"]),
    choose([-1, -1, pick(steps.length + 1)]), !faults || pick(5) !== 0, false);
}

const smoke = (label, wire) => console.log(["smoke", label, wire.join(" ")].join("\t"));
smoke("first_line L", ["first", hex("한😀".repeat(1200) + "\nend")]);
for (const [label, size] of [["M", 120], ["L", 2400]]) {
  const tools = Array(12).fill(hex("browser_read"));
  const texts = Array(12).fill(hex("한😀".repeat(size) + "\nbody"));
  const events = Array(36).fill(hex("event ".repeat(size / 12)));
  smoke("run_text " + label, ["render", hex("head"), hex("not run"), hex("last"),
    tools.length, ...tools, texts.length, ...texts, ...texts.map(() => 3), events.length, ...events]);
}
smoke("step_code tiny", ["step", hex("browser_click")]);
