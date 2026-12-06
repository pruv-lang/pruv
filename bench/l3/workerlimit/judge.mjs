// LMAP-OM. Compare pinned Lair source with an independent verdict model.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const excerpts = [
  [
    "src/backend/worker-limit.ts",
    10,
    [
      "export function workerLimitReason(engine: EngineId, error: unknown): keyof typeof HANDOFF_REASONS | undefined {",
      "  if (error instanceof EngineFailure) return error.failure === 'usage-limit' ? 'usage-limit' : error.failure === 'retry-later' && error.cause === 'overloaded' ? 'overloaded' : undefined;",
      "  if (!(error instanceof Error) || error.name === 'AbortError' || error instanceof WorkerTimeoutError) return undefined;",
      "  const text = error.message;",
      "  // Codex 작업자의 한도·과부하는 codexErrorInfo 분류(codex-app-server.ts codexFailureKind)로 EngineFailure 가 되어 위에서 이미 걸린다. 글 판정은 하지 않는다.",
      "  if (engine === 'codex') return undefined;",
      "  if (engine === 'grok') return grokFailureOf(text) === 'usage-limit' ? 'usage-limit' : grokFailureCause(text) === 'overloaded' ? 'overloaded' : undefined;",
      "  return claudeFailureKind(undefined, text, false) === 'usage-limit' ? 'usage-limit' : claudeFailureCause(undefined, text) === 'overloaded' ? 'overloaded' : undefined;",
      "}"
    ]
  ],
  [
    "src/backend/worker-limit.ts",
    24,
    [
      "export function limitEventState(info: EngineInfo, event: Extract<EngineEvent, { kind: 'limit' }>): EngineInfo {",
      "  let next = info;",
      "  if (event.windows?.length) next = { ...next, limits: mergeLimits(next.limits, event.windows, event.full === true) };",
      "  const credits = event.credits;",
      "  const now = next.limits?.credits;",
      "  // 세 칸이 모두 같으면 같은 객체를 유지해 다시 그리기가 일어나지 않게 한다.",
      "  if (credits && (credits.hasCredits !== now?.hasCredits || credits.unlimited !== now?.unlimited || credits.balance !== now?.balance)) {",
      "    next = { ...next, limits: next.limits ? { ...next.limits, credits } : { windows: [], credits } };",
      "  }",
      "  if (event.status === 'rejected') return { ...next, available: true, state: 'usage-limit', ...(event.resetsAt ? { limitResetsAt: event.resetsAt } : {}) };",
      "  if (event.status !== 'allowed' || (next.state !== 'usage-limit' && !hasLiveLimitEvidence(next.limits))) return next;",
      "  // 성공한 요청은 한도가 풀렸다는 증거라 요청 전용 창도 지운다(B-180 G2·G5).",
      "  const { limitResetsAt: _reset, limits: _limits, ...rest } = next;",
      "  const limits = withoutRequestOnlyWindows(next.limits);",
      "  return { ...rest, state: next.state === 'usage-limit' ? 'ready' : next.state, ...(limits ? { limits } : {}) };",
      "}"
    ]
  ],
  [
    "src/backend/worker-limit.ts",
    45,
    [
      "export function workerLimitState(previous: EngineInfo | undefined, engine: EngineId, error: unknown): EngineInfo | undefined {",
      "  if (!previous || workerLimitReason(engine, error) !== 'usage-limit') return undefined;",
      "  const windows = error instanceof EngineFailure ? error.windows : undefined;",
      "  // Grok 의 429·rate limit 글은 너무 잦은 요청(일시 제한)일 수도 있어, 무료 한도 원문에서 읽은 창이 있을 때만 계정 한도로 기록한다(B-180 감사 2).",
      "  if (engine === 'grok' && !windows?.length) return undefined;",
      "  if (!windows?.length) return previous.state === 'usage-limit' ? undefined : { ...previous, available: true, state: 'usage-limit' };",
      "  return { ...previous, available: true, state: 'usage-limit', limits: mergeLimits(previous.limits, windows, false) };",
      "}"
    ]
  ],
  [
    "src/backend/delegation/worker-account.ts",
    23,
    [
      "export function resolveWorkerAccount(deps: WorkerAccountDeps, sessionId: string, turnId: string, engine: EngineId, accountId: string | undefined,",
      "  useCredits: boolean): { ref?: AccountRef; account?: { id: string; name: string }; error?: string } {",
      "  // 계정 번호가 없으면 엔진 로그인이다. 제거한 로그인은 거절하고 다른 계정으로 내려가지 않는다. 작업자 해석·넘김·직접 위임·스킬 번역이 모두 이 자리를 지난다(docs/notes/settings-accounts-2026-10-08.md 3번 S3).",
      "  if (!accountId) {",
      "    const removed = deps.engineLoginBlocked(engine);",
      "    return removed ? { error: removed.text } : (useCredits ? limitBlocksPicked(engine, deps.engineInfo(engine), deps.defaultCreditUse(engine)) : limitBlocksNoCredits(engine, deps.engineInfo(engine))) ? { error: workerLimitedText(ENGINE_LABELS[engine]) } : {};",
      "  }",
      "  const readiness = deps.readiness(accountId);",
      "  if (!readiness || readiness.engine !== engine) return { error: '그 계정이 없어.' };",
      "  const name = readiness.name;",
      "  if (readiness.blocked) return { error: `${name} 계정을 지금 쓸 수 없어. ${readiness.blocked}` };",
      "  const info = readiness.info;",
      "  if (info.state === 'login-required') return { error: `${name} 계정에 로그인이 필요해.` };",
      "  if (useCredits ? limitBlocksPicked(engine, info, readiness.creditUse === true) : limitBlocksNoCredits(engine, info)) return { error: workerLimitedText(name) };",
      "  if (info.state === 'missing' || info.state === 'unsupported-version') return { error: `${name} 계정의 엔진을 쓸 수 없어. ${info.detail}` };",
      "  // 연결 계정의 설정·키는 메인 요청이 고정한 사본이 있으면 그 계정일 때만 같이 쓴다.",
      "  const sameAsMain = deps.turnAccountId(sessionId, turnId) === accountId;",
      "  try { return { ref: deps.refOf(accountId, sameAsMain ? turnId : undefined), account: { id: accountId, name } }; }",
      "  catch (error) { return { error: message(error) }; }",
      "}"
    ]
  ]
];

const bits = [0, 1];
const three = [0, 1, 2];
const balances = ['', '0', '12.5', '-1'];
const domains = {
  R: [three, three, three, bits, bits, bits],
  C: [bits, bits, bits, balances, bits, bits, bits, bits, balances, bits],
  E: [three, [0, 1, 2, 3], bits, bits],
  W: [bits, three, three, three, bits],
  A: [bits, bits, bits, bits, bits, three, bits, bits],
};

function buildCases(seed, count) {
  const cases = [];
  function add(kind, args) {
    cases.push([kind, ...args.map(value => value === '' ? '-' : value)].join(' '));
  }
  for (const [kind, columns] of Object.entries(domains)) {
    const tuples = columns.reduce(
      (prefixes, values) => prefixes.flatMap(prefix => values.map(value => [...prefix, value])),
      [[]],
    );
    for (const args of tuples) add(kind, args);
  }
  let state = (seed >>> 0) || 1;
  function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
  }
  for (let i = 0; i < count; i++) {
    add('A', domains.A.map(values => values[next() % values.length]));
  }
  return cases;
}

function spec(kind, args) {
  switch (kind) {
    case 'R': {
      const [engine, error, failure, cause, usage, overload] = args;
      if (error === 0) return [0, 1, 2 * cause][failure];
      return error === 2 && engine !== 0 ? (usage || 2 * overload) : 0;
    }
    case 'C': {
      const [event, eh, eu, eb, ep, current, ch, cu, cb, cp] = args;
      const eventTuple = [eh, eu, ep ? eb : null];
      const currentTuple = [ch, cu, cp ? cb : null];
      return Number(event && (!current || eventTuple.some((value, i) => value !== currentTuple[i])));
    }
    case 'E': {
      const [state, status, reset, evidence] = args;
      if (status === 3) return 1 + reset;
      return status === 1 && (state === 1 || evidence) ? (state === 1 ? 3 : 4) : 0;
    }
    case 'W': {
      const [previous, state, engine, reason, windows] = args;
      if (!previous || reason !== 1) return 0;
      return windows ? 2 : Number(state !== 1 && engine !== 1);
    }
    case 'A': {
      const [id, removed, found, match, blocked, state, limited, pinned] = args;
      const outcomes = id
        ? [[!found || !match, 2], [blocked, 3], [state === 1, 4], [limited, 5],
          [state === 2, 6], [true, 7 + pinned]]
        : [[removed, 1], [limited, 5], [true, 0]];
      return outcomes.find(([applies]) => applies)[1];
    }
    default: throw new Error('unknown entry ' + kind);
  }
}

function loadLair(copy, stubs) {
  const files = new Map();
  const source = excerpts.map(([file, first, lines]) => {
    if (!files.has(file)) {
      const raw = copy ? readFileSync(join(copy, file), 'utf8')
        : execFileSync('git', ['-C', '/Users/spica4345/Projects/lair', 'show', 'ea9c703a:' + file],
          { encoding: 'utf8' });
      files.set(file, raw.split(/\r?\n/));
    }
    return lines.map((line, offset) => {
      const number = first + offset;
      const actual = files.get(file)[number - 1];
      assert.equal(actual, line, file + ':' + number);
      return actual;
    }).join('\n');
  }).join('\n').replace(/^export /gm, '');
  return runInNewContext(stripTypeScriptTypes(source) +
    '\n({ workerLimitReason, limitEventState, workerLimitState, resolveWorkerAccount });', stubs);
}

function makeOracle(copy) {
  class EngineFailure extends Error {}
  class WorkerTimeoutError extends Error {}
  let textUsage, textOverload, live, blocks;
  const usage = () => textUsage ? 'usage-limit' : undefined;
  const cause = () => textOverload ? 'overloaded' : undefined;
  const engines = ['codex', 'grok', 'claude'];
  const labels = { codex: 'Codex', grok: 'Grok', claude: 'Claude' };
  const resetTime = '2030-01-01T00:00:00Z';
  const priorReset = '2029-01-01T00:00:00Z';
  const limitedText = name => name + ' 계정이 사용 한도에 걸렸어.';
  const lair = loadLair(copy, {
    Error, EngineFailure, WorkerTimeoutError,
    claudeFailureKind: usage, claudeFailureCause: cause,
    grokFailureOf: usage, grokFailureCause: cause,
    mergeLimits: (previous, windows, full) => ({
      ...previous, windows: [...(previous?.windows ?? []), ...windows], merged: true, full,
    }),
    hasLiveLimitEvidence: () => Boolean(live),
    withoutRequestOnlyWindows: limits => limits?.retained,
    limitBlocksPicked: () => Boolean(blocks),
    limitBlocksNoCredits: () => Boolean(blocks),
    ENGINE_LABELS: labels, workerLimitedText: limitedText, message: error => error.message,
  });
  const reasons = [undefined, 'usage-limit', 'overloaded'];
  const failures = ['other', 'usage-limit', 'retry-later'];
  const states = ['ready', 'usage-limit', 'other'];
  const statuses = [undefined, 'allowed', 'allowed_warning', 'rejected'];
  const eventWindow = { id: 'event' };

  function engineFailure(failure, overloaded, windows) {
    return Object.assign(new EngineFailure('classified'), {
      failure, cause: overloaded ? 'overloaded' : undefined, windows,
    });
  }

  function accountCode(args, unavailable, useCredits) {
    const [id, removed, found, match, blocked, state, limited, pinned] = args;
    blocks = limited;
    const name = 'Worker account';
    const info = { state: ['ready', 'login-required', unavailable][state], detail: 'detail' };
    const accountId = 'account-id';
    const turnId = 'main-turn';
    const ref = {};
    const refCalls = [];
    const deps = {
      engineLoginBlocked: () => removed ? { text: 'login removed' } : undefined,
      engineInfo: () => info,
      defaultCreditUse: () => true,
      readiness: () => found ? { engine: match ? 'codex' : 'grok', name, info,
        blocked: blocked ? 'blocked' : undefined, creditUse: true } : undefined,
      turnAccountId: () => pinned ? accountId : 'another-account',
      refOf: (...args) => { refCalls.push(args); return ref; },
    };
    const result = lair.resolveWorkerAccount(deps, 'session', turnId, 'codex',
      id ? accountId : undefined, useCredits);
    if (result.error !== undefined) {
      assert.equal(refCalls.length, 0);
      const errors = new Map([
        ['login removed', 1], ['그 계정이 없어.', 2],
        [name + ' 계정을 지금 쓸 수 없어. blocked', 3],
        [name + ' 계정에 로그인이 필요해.', 4],
        [limitedText(name), 5], [limitedText(labels.codex), 5],
        [name + ' 계정의 엔진을 쓸 수 없어. detail', 6],
      ]);
      assert.ok(errors.has(result.error), result.error);
      return errors.get(result.error);
    }
    if (!Object.keys(result).length) {
      assert.equal(refCalls.length, 0);
      return 0;
    }
    assert.equal(result.ref, ref);
    assert.equal(result.account.id, accountId);
    assert.equal(result.account.name, name);
    assert.equal(refCalls.length, 1);
    const [refId, refTurn] = refCalls[0];
    assert.equal(refId, accountId);
    assert.ok(refTurn === undefined || refTurn === turnId);
    return refTurn === undefined ? 7 : 8;
  }

  return function actual(kind, args) {
    switch (kind) {
      case 'R': {
        const [engine, error, failure, overloaded, usage, overload] = args;
        textUsage = usage;
        textOverload = overload;
        const errors = [
          [engineFailure(failures[failure], overloaded)],
          ['not an Error', Object.assign(new Error('aborted'), { name: 'AbortError' }),
            new WorkerTimeoutError('timeout')],
          [new Error('text')],
        ][error];
        const codes = errors.map(value => reasons.indexOf(lair.workerLimitReason(engines[engine], value)));
        assert.ok(codes.every(code => code >= 0 && code === codes[0]));
        return codes[0];
      }
      case 'C': {
        const [event, eh, eu, eb, ep, current, ch, cu, cb, cp] = args;
        const creditsOf = (has, unlimited, balance, present) => ({
          hasCredits: Boolean(has), unlimited: Boolean(unlimited), ...(present ? { balance } : {}),
        });
        const before = current ? creditsOf(ch, cu, cb, cp) : undefined;
        const credits = event ? creditsOf(eh, eu, eb, ep) : undefined;
        const info = { state: 'ready', ...(before ? { limits: { credits: before, windows: [] } } : {}) };
        const after = lair.limitEventState(info, { credits }).limits?.credits;
        if (after === before) return 0;
        assert.equal(after, credits);
        assert.ok(credits);
        return 1;
      }
      case 'E': {
        const [state, status, reset, evidence] = args;
        live = evidence;
        const retained = { windows: [] };
        const info = { state: states[state], limits: { retained },
          ...(status === 3 ? {} : { limitResetsAt: priorReset }) };
        const result = lair.limitEventState(info, {
          status: statuses[status], resetsAt: reset ? resetTime : undefined,
        });
        if (result === info) return 0;
        if (result.available === true && result.state === 'usage-limit') {
          assert.ok(result.limitResetsAt === undefined || result.limitResetsAt === resetTime);
          return result.limitResetsAt === undefined ? 1 : 2;
        }
        assert.ok(!Object.hasOwn(result, 'limitResetsAt'));
        assert.equal(result.limits, retained);
        assert.equal(result.state, state === 1 ? 'ready' : info.state);
        return state === 1 ? 3 : 4;
      }
      case 'W': {
        const [previous, state, engine, reason, windows] = args;
        const limits = { windows: [{ id: 'previous' }] };
        const info = previous ? { state: states[state], limits, limitResetsAt: priorReset } : undefined;
        const error = engineFailure(failures[reason], reason === 2, windows ? [eventWindow] : undefined);
        const result = lair.workerLimitState(info, engines[engine], error);
        if (result === undefined) return 0;
        assert.equal(result.state, 'usage-limit');
        assert.equal(result.available, true);
        assert.equal(result.limitResetsAt, priorReset);
        if (result.limits === limits) return 1;
        assert.equal(result.limits.merged, true);
        assert.equal(result.limits.full, false);
        assert.deepEqual(Array.from(result.limits.windows), [...limits.windows, eventWindow]);
        return 2;
      }
      case 'A': {
        const code = accountCode(args, 'missing', true);
        for (const unavailable of ['missing', 'unsupported-version']) {
          for (const useCredits of bits) assert.equal(accountCode(args, unavailable, Boolean(useCredits)), code);
        }
        return code;
      }
      default: throw new Error('unknown entry ' + kind);
    }
  };
}

function judge(copy, casesPath, harnessPath) {
  const actual = makeOracle(copy);
  const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
  let failed = false;
  const results = cases.map(line => {
    const [kind, ...words] = line.split(' ');
    assert.equal(words.length, domains[kind].length, line);
    const args = words.map((word, i) => {
      const value = kind === 'C' && (i === 3 || i === 8)
        ? (word === '-' ? '' : word) : Number(word);
      assert.ok(domains[kind][i].includes(value), line);
      return value;
    });
    const ts = actual(kind, args);
    const expected = spec(kind, args);
    if (ts !== expected) {
      failed = true;
      process.stderr.write(line + '\n');
    }
    return [ts, expected, '-'].join('\t');
  });
  if (harnessPath) writeFileSync(harnessPath, cases.join('\n') + '\n');
  process.stdout.write(results.join('\n') + '\n');
  if (failed) process.exitCode = 1;
}

const cli = process.argv.slice(2);
if (cli[0] === '--generate') {
  const [, file, seed, count] = cli;
  assert.ok(cli.length === 4 && Number.isSafeInteger(Number(seed))
    && Number.isSafeInteger(Number(count)) && Number(count) >= 0);
  writeFileSync(file, JSON.stringify({ cases: buildCases(Number(seed), Number(count)) }) + '\n');
} else {
  const copy = cli[0] === '--lair-copy' ? cli.splice(0, 2)[1] : undefined;
  assert.ok(cli.length === 1 || cli.length === 2,
    'usage: node judge.mjs [--lair-copy DIR] cases.json [harness-cases.txt]');
  judge(copy, ...cli);
}
