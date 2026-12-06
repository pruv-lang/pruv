// Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const sourcePath = 'src/backend/automation/task-browser.ts';
const excerpts = [
  [3, [
    "import { randomUUID } from 'node:crypto';",
    "import { TASK_NATIVE_OPS, TASK_OP_MUTATES, TASK_READ_LIMITS, type TaskHandoff, type TaskHandoffClosed, type TaskNativeRelease, type TaskOp, type TaskOpCall, type TaskOpCancel, type TaskOpError, type TaskOpResult } from '../../shared/automation-ops';",
    "import type { TaskBrowser } from './action-types';",
  ]],
  [8, [
    "const OP_TIMEOUT_MS = 30_000;",
    "const GOTO_TIMEOUT_MS = 60_000;",
    "/** 바꾸는 조작은 마감 뒤에도 데스크톱의 답(보냈는지)을 이만큼 더 기다린다. */",
    "const REPLY_GRACE_MS = 5000;",
  ]],
  [15, [
    "export function createTaskOpExchange() {",
    "  let sender: ((message: Outgoing) => void) | null = null;",
    "  const waits = new Map<string, { id: string; mutating: boolean; posted: boolean; finish(result: TaskOpResult): void }>();",
    "  const closedListeners = new Set<(scheduleId: string) => void>();",
    "  const failed = (callId: string, error: TaskOpError, sent: TaskOpResult['sent']): TaskOpResult => ({ kind: 'task-op-result', callId, ok: false, error, sent });",
    "  /** 데스크톱에 그 호출을 더 보내지 말라고 알린다. */",
    "  const abandon = (callId: string): void => { try { sender?.({ kind: 'task-op-call', cancel: true, callId }); } catch { /* 끊긴 통로 */ } };",
    "  /** 기다리는 호출을 끝낸다. 이미 보낸 바꾸는 조작은 보냈는지 모른다. */",
    "  const cancel = (scheduleId?: string): void => {",
    "    for (const [callId, wait] of waits) {",
    "      if (scheduleId && wait.id !== scheduleId) continue;",
    "      abandon(callId);",
    "      wait.finish(failed(callId, 'closing', wait.mutating && wait.posted ? 'unknown' : false));",
    "    }",
    "  };",
    "  return {",
    "    bind(send: typeof sender): void { if (!send) cancel(); sender = send; },",
    "    cancel,",
  ]],
  [49, [
    "    receive(data: unknown): void {",
    "      const closed = data as TaskHandoffClosed | null;",
    "      if (closed?.kind === 'task-handoff-closed') {",
    "        if (typeof closed.scheduleId === 'string') for (const listener of closedListeners) { try { listener(closed.scheduleId); } catch { /* 받는 쪽 오류는 통로를 막지 않는다 */ } }",
    "        return;",
    "      }",
    "      const r = data as TaskOpResult | null;",
    "      if (!r || r.kind !== 'task-op-result' || typeof r.callId !== 'string' || typeof r.ok !== 'boolean') return;",
    "      const sent = r.sent === true || r.sent === false || r.sent === 'unknown' ? r.sent : 'unknown';",
    "      waits.get(r.callId)?.finish({ ...r, sent });",
    "    },",
    "    call(input: Omit<TaskOpCall, 'kind' | 'callId' | 'deadline'>, signal?: AbortSignal): Promise<TaskOpResult> {",
    "      const callId = randomUUID();",
    "      if (!sender) return Promise.resolve(failed(callId, 'no-desktop', false));",
    "      if (signal?.aborted) return Promise.resolve(failed(callId, 'closing', false));",
    "      const op = input.op.op;",
    "      // wait 의 식은 쪽 세계에서 돌아 쪽을 바꿀 수 있으니 바꾸는 조작으로 다룬다.",
    "      const mutating = TASK_OP_MUTATES[op] || (input.op.op === 'wait' && input.op.expression !== undefined);",
    "      // wait 는 자기 제한 시간이 30초를 넘을 수 있어 그만큼 기다린다(데스크톱이 먼저 timeout 으로 답하게 여유를 둔다).",
    "      const ms = input.op.op === 'wait' ? (input.op.timeoutMs ?? TASK_READ_LIMITS.waitMs) + REPLY_GRACE_MS",
    "        : op === 'goto' || op === 'handoff-show' ? GOTO_TIMEOUT_MS : OP_TIMEOUT_MS;",
    "      return new Promise(resolve => {",
    "        const wait = { id: input.scheduleId, mutating, posted: false, finish: (_result: TaskOpResult) => undefined as void };",
    "        // 바꾸는 조작은 취소를 알리고 데스크톱의 답을 기다린다. 기다림만 멈추면 늦은 클릭을 모른다.",
    "        const abort = () => {",
    "          abandon(callId);",
    "          if (!mutating) wait.finish(failed(callId, 'closing', false));",
    "        };",
    "        const timer = setTimeout(() => {",
    "          abandon(callId);",
    "          wait.finish(failed(callId, 'timeout', mutating ? 'unknown' : false));",
    "        }, ms + (mutating ? REPLY_GRACE_MS : 0));",
    "        timer.unref();",
    "        wait.finish = (result: TaskOpResult) => {",
    "          if (!waits.delete(callId)) return;",
    "          clearTimeout(timer);",
    "          signal?.removeEventListener('abort', abort);",
    "          resolve(result);",
    "        };",
    "        waits.set(callId, wait);",
    "        signal?.addEventListener('abort', abort, { once: true });",
    "        try {",
    "          sender!({ ...input, kind: 'task-op-call', callId, deadline: Date.now() + ms });",
    "          wait.posted = true;",
    "        } catch { wait.finish(failed(callId, 'no-desktop', false)); }",
    "      });",
    "    },",
    "  };",
    "}",
  ]],
  [103, [
    "export function createTaskBrowser(deps: {",
    "  target(scheduleId: string): { url: string; profile?: string; folder: string } | undefined;",
    "  held(scheduleId: string): boolean;",
    "  exchange?: Pick<ReturnType<typeof createTaskOpExchange>, 'call'>;",
    "}): TaskBrowser {",
    "  const exchange = deps.exchange ?? taskOpsExchange;",
    "  const queues = new Map<string, Promise<unknown>>();",
    "  return {",
    "    op(scheduleId: string, op: TaskOp, signal?: AbortSignal): Promise<TaskOpResult> {",
    "      const before = queues.get(scheduleId) ?? Promise.resolve();",
    "      const next = before.catch(() => undefined).then((): Promise<TaskOpResult> | TaskOpResult => {",
    "        const callId = randomUUID();",
    "        const refused = (error: TaskOpError): TaskOpResult => ({ kind: 'task-op-result', callId, ok: false, error, sent: false });",
    "        if (signal?.aborted) return refused('closing');",
    "        // 창·클립보드·단축키 읽기는 탭이 없어도(시작 주소 없는 작업) 보낸다.",
    "        const target = deps.target(scheduleId) ?? (op.op in TASK_NATIVE_OPS ? { url: '', folder: '' } : undefined);",
    "        if (!target) return refused('not-found');",
    "        if (deps.held(scheduleId)) return refused('waiting-human');",
    "        return exchange.call({ scheduleId, url: target.url, ...(target.profile ? { profile: target.profile } : {}), folder: target.folder, op }, signal);",
    "      });",
    "      queues.set(scheduleId, next);",
    "      // 줄 끝이 이 호출이면 끝난 뒤 지도에서 뺀다(작업이 지워져도 남지 않게).",
    "      void next.finally(() => { if (queues.get(scheduleId) === next) queues.delete(scheduleId); }).catch(() => undefined);",
    "      return next;",
    "    },",
    "  };",
    "}",
  ]],
];

const ops = ['read', 'click', 'fill', 'press', 'goto', 'screenshot', 'handoff-show', 'evaluate',
  'fetch', 'wait', 'windows', 'clipboard', 'hotkey', 'cookies', 'clear-site-data'];
const codes = [...ops.keys(), -1, 15];
const bits = [0, 1];
const timeouts = [0, 1, 1000, 30000, 59999, 60000, 1000000000];
const domains = {
  op_mutates: [codes], op_native: [codes], op_mutating: [codes, bits],
  op_ms: [codes, bits, timeouts], timer_ms: [codes, bits, bits, timeouts],
  call_refusal: [bits, bits], cancel_sent: [bits, bits], abort_action: [bits],
  timeout_sent: [bits], receive_accepts: [bits, bits, bits], receive_sent: [[0, 1, 2, 3]],
  op_refusal: [bits, bits, codes, bits],
};
const timeoutColumn = { op_ms: 2, timer_ms: 3 };

function buildCases(seed, count) {
  const cases = [];
  function add(row, columns) {
    if (columns.length === 0) {
      cases.push(row.join(' '));
      return;
    }
    const [values, ...rest] = columns;
    for (const value of values) add([...row, value], rest);
  }
  for (const [entry, columns] of Object.entries(domains)) add([entry], columns);

  let state = (seed >>> 0) || 1;
  function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
  }
  const entries = Object.keys(domains);
  for (let i = 0; i < count; i++) {
    const entry = entries[i % entries.length];
    const args = domains[entry].map((values, column) =>
      column === timeoutColumn[entry] ? next() % 1000000001 : values[next() % values.length]);
    cases.push([entry, ...args].join(' '));
  }
  return cases;
}

function spec(entry, [a, b, c, d]) {
  const writes = op => [1, 2, 3, 4, 7, 8, 14].includes(op);
  const native = op => op >= 10 && op <= 12;
  const mutating = (op, expr) => writes(op) || (op === 9 && expr === 1);
  const duration = (op, hasTimeout, timeout) => {
    if (op === 9) return 5000 + (hasTimeout ? timeout : 60000);
    return [4, 6].includes(op) ? 60000 : 30000;
  };
  switch (entry) {
    case 'op_mutates': return Number(writes(a));
    case 'op_native': return Number(native(a));
    case 'op_mutating': return Number(mutating(a, b));
    case 'op_ms': return duration(a, b, c);
    case 'timer_ms': return duration(a, c, d) + 5000 * Number(mutating(a, b));
    case 'call_refusal': return a ? (b ? 2 : 0) : 1;
    case 'cancel_sent': return 2 * (a && b);
    case 'abort_action': return 3 * a;
    case 'timeout_sent': return 2 * a;
    case 'receive_accepts': return a * b * c;
    case 'receive_sent': return [1, 0, 2, 2][a];
    case 'op_refusal': return a ? 1 : (!b && !native(c) ? 2 : 3 * d);
    default: throw new Error('unknown entry ' + entry);
  }
}

function loadSource(copy) {
  const source = copy === undefined
    ? execFileSync('git', ['-C', '/Users/spica4345/Projects/lair', 'show', 'ea9c703a:' + sourcePath], { encoding: 'utf8' })
    : readFileSync(join(copy, sourcePath), 'utf8');
  const lines = source.split(/\r?\n/);
  for (const [start, expected] of excerpts) {
    assert.deepEqual(lines.slice(start - 1, start - 1 + expected.length), expected,
      sourcePath + ':' + start + ' excerpt changed');
  }
  return stripTypeScriptTypes(source.replace(/^import .*$/gm, '').replace(/^export /gm, ''))
    + '\n({ createTaskOpExchange, createTaskBrowser });';
}

function fakeSignal(aborted) {
  const listeners = new Set();
  return {
    aborted: Boolean(aborted),
    addEventListener(type, fn) {
      assert.equal(type, 'abort');
      listeners.add(fn);
    },
    removeEventListener(type, fn) {
      assert.equal(type, 'abort');
      listeners.delete(fn);
    },
    abort() {
      if (this.aborted) return;
      this.aborted = true;
      for (const fn of listeners) fn();
    },
  };
}

function operation(code, expression, hasTimeout, timeoutMs) {
  const op = { op: ops[code] ?? 'out-of-range-' + code };
  if (expression) op.expression = '';
  if (hasTimeout) op.timeoutMs = timeoutMs;
  return op;
}

const target = { url: 'https://example.invalid/', folder: '' };
const now = 123456;
const reply = callId => ({ kind: 'task-op-result', callId, ok: true });
function sentCode(sent) {
  assert.ok([false, true, 'unknown'].includes(sent), 'unexpected sent value ' + sent);
  return sent === 'unknown' ? 2 : Number(sent);
}
function failure(result, error) {
  assert.equal(result.ok, false);
  assert.equal(result.error, error);
  return sentCode(result.sent);
}

function makeOracle(copy) {
  let timer;
  let nextId = 0;
  const lair = runInNewContext(loadSource(copy), {
    TASK_READ_LIMITS: { waitMs: 60000 },
    TASK_OP_MUTATES: {
      read: false, click: true, fill: true, press: true, goto: true, screenshot: false,
      'handoff-show': false, evaluate: true, fetch: true, wait: false, windows: false,
      clipboard: false, hotkey: false, cookies: false, 'clear-site-data': true,
    },
    TASK_NATIVE_OPS: { windows: true, clipboard: true, hotkey: true },
    randomUUID: () => 'call-' + ++nextId,
    Date: { now: () => now },
    setTimeout(fire, delay) {
      timer = { fire, delay, unref() {} };
      return timer;
    },
    clearTimeout(handle) {
      assert.equal(handle, timer);
      timer = undefined;
    },
  }, { filename: sourcePath });

  function start(op, { hasSender = 1, aborted = 0, cancelBeforePost = false } = {}) {
    assert.equal(timer, undefined);
    const exchange = lair.createTaskOpExchange();
    const signal = fakeSignal(aborted);
    let postedCall;
    if (hasSender) exchange.bind(message => {
      if (message.cancel) return;
      postedCall = message;
      if (cancelBeforePost) exchange.cancel();
    });
    const promise = exchange.call({ scheduleId: 'schedule', ...target, op }, signal);
    const call = { exchange, signal, promise, postedCall, timer, result: undefined };
    promise.then(result => { call.result = result; });
    return call;
  }

  function complete(call) {
    call.exchange.receive({ ...reply(call.postedCall.callId), sent: false });
    return call.promise;
  }

  function expire(call) {
    call.timer.fire();
    return call.promise;
  }

  async function browserRefusal(aborted, hasTarget, op, held) {
    let forwarded = false;
    const browser = lair.createTaskBrowser({
      target: () => hasTarget ? target : undefined,
      held: () => Boolean(held),
      exchange: { call: async () => {
        forwarded = true;
        return { ...reply('forwarded'), sent: false };
      } },
    });
    const result = await browser.op('schedule', op, fakeSignal(aborted));
    if (forwarded) {
      assert.equal(result.ok, true);
      return 0;
    }
    const code = ['closing', 'not-found', 'waiting-human'].indexOf(result.error) + 1;
    assert.ok(code > 0);
    assert.equal(failure(result, result.error), 0);
    return code;
  }

  return async (entry, [a, b, c, d]) => {
    switch (entry) {
      case 'op_mutates':
      case 'op_mutating':
        return Number(failure(await expire(start(operation(a, b))), 'timeout') === 2);
      case 'op_native': return Number(await browserRefusal(0, 0, operation(a), 0) === 0);
      case 'op_ms':
      case 'timer_ms': {
        const call = start(entry === 'op_ms' ? operation(a, 0, b, c) : operation(a, b, c, d));
        await complete(call);
        return entry === 'op_ms' ? call.postedCall.deadline - now : call.timer.delay;
      }
      case 'call_refusal': {
        const call = start(operation(0), { hasSender: a, aborted: b });
        if (call.postedCall) {
          await complete(call);
          return 0;
        }
        const result = await call.promise;
        const code = ['no-desktop', 'closing'].indexOf(result.error) + 1;
        assert.ok(code > 0);
        assert.equal(failure(result, result.error), 0);
        return code;
      }
      case 'cancel_sent': {
        // The sender can cancel synchronously before call() marks the wait posted.
        const call = start(operation(a), { cancelBeforePost: !b });
        if (b) call.exchange.cancel();
        return failure(await call.promise, 'closing');
      }
      case 'abort_action': {
        const call = start(operation(a));
        call.signal.abort();
        await Promise.resolve();
        if (call.result) return failure(call.result, 'closing');
        assert.equal((await complete(call)).ok, true);
        return 3;
      }
      case 'timeout_sent': return failure(await expire(start(operation(a))), 'timeout');
      case 'receive_accepts': {
        const call = start(operation(0));
        const result = reply(call.postedCall.callId);
        call.exchange.receive({
          ...result,
          kind: a ? result.kind : 'other',
          callId: b ? result.callId : 42,
          ok: c ? false : 'false',
        });
        await Promise.resolve();
        const accepted = Number(call.result !== undefined);
        if (!accepted) assert.equal((await complete(call)).ok, true);
        return accepted;
      }
      case 'receive_sent': {
        const call = start(operation(0));
        const value = [true, false, 'unknown', 'x'][a];
        call.exchange.receive({ ...reply(call.postedCall.callId), sent: value });
        const code = sentCode((await call.promise).sent);
        if (a === 3) {
          const missing = start(operation(0));
          missing.exchange.receive(reply(missing.postedCall.callId));
          assert.equal(sentCode((await missing.promise).sent), code);
        }
        return code;
      }
      case 'op_refusal': return browserRefusal(a, b, operation(c), d);
      default: throw new Error('unknown entry ' + entry);
    }
  };
}

async function judge(copy, casesPath, harnessPath) {
  const actual = makeOracle(copy);
  const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
  const results = [];
  for (const line of cases) {
    const [entry, ...words] = line.split(' ');
    assert.equal(words.length, domains[entry].length, line);
    const args = words.map((word, i) => {
      const value = Number(word);
      assert.match(word, /^-?\d+$/, line);
      assert.ok(i === timeoutColumn[entry]
        ? Number.isInteger(value) && value >= 0 && value <= 1000000000
        : domains[entry][i].includes(value), line);
      return value;
    });
    const ts = await actual(entry, args);
    const expected = spec(entry, args);
    assert.equal(ts, expected, line);
    results.push([ts, expected, '-'].join('\t'));
  }
  if (harnessPath) writeFileSync(harnessPath, cases.join('\n') + '\n');
  process.stdout.write(results.join('\n') + '\n');
}

const cli = process.argv.slice(2);
if (cli[0] === '--generate') {
  const [, file = 'cases.json', seed = '1', count = '2400'] = cli;
  assert.ok(cli.length <= 4 && Number.isSafeInteger(Number(seed))
    && Number.isSafeInteger(Number(count)) && Number(count) >= 0);
  writeFileSync(file, JSON.stringify({ cases: buildCases(Number(seed), Number(count)) }) + '\n');
} else {
  const copy = cli[0] === '--lair-copy' ? cli.splice(0, 2)[1] : undefined;
  assert.ok(cli.length === 1 || cli.length === 2,
    'usage: node judge.mjs [--lair-copy DIR] cases.json [harness-cases.txt]');
  await judge(copy, ...cli);
}
