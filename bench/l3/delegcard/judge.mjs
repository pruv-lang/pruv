import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

// Literal lines at 6e7cbdaa, including the two constants and active().
const pinned = {
  delegation: [
    [32, [
      "const WARN_SEC = 180;",
    ]],
    [38, [
      "const longSec = (item: DelayItem): number => item.mode === 'command' ? delegationLongSeconds(item) : Infinity;",
      "const warnSec = (item: DelayItem): number => {",
      "  if (item.mode === 'command') return WARN_SEC;",
      "  const at = (delegationWarnAt(item) - Date.parse(item.createdAt)) / 1000;",
      "  return Number.isFinite(at) ? Math.max(0, at) : Infinity;",
      "};",
    ]],
    [47, [
      "const endedLabel = (status: Exclude<Delegation['status'], 'running'>, outcome: Delegation['outcome'], waitingApply = false): string => {",
      "  const shown = status === 'completed' && (outcome === 'partial' || outcome === 'blocked' || outcome === 'unstructured') ? outcome",
      "    : status === 'failed' && outcome === 'empty' ? outcome : undefined;",
      "  return resultText(shown ? `result.deleg.outcome.${shown}` : status === 'completed' && waitingApply ? 'result.deleg.ended.applyWaiting' : `result.deleg.ended.${status}`);",
      "};",
    ]],
    [53, [
      "const applyWaiting = (item: Delegation): boolean => item.applyWaiting === true;",
    ]],
    [71, [
      "function splitTag(name: string): { name: string; tag: string } {",
      "  const found = /^(.*\\S)\\s*(\\([^()]*\\))$/.exec(name);",
      "  return found ? { name: found[1], tag: found[2] } : { name, tag: '' };",
      "}",
    ]],
    [96, [
      "function firstLine(text: string): string {",
      "  return text.split('\\n').map(line => line.trim()).find(Boolean) ?? '';",
      "}",
    ]],
    [101, [
      "const DEADLINE_SOON_SEC = 300;",
    ]],
    [104, [
      "function deadlineText(left: number): string {",
      "  if (!Number.isFinite(left) || left > DEADLINE_SOON_SEC) return '';",
      "  return left > 0 ? resultText('result.deleg.card.deadlineSoon', { time: formatElapsed(left) }) : resultText('result.deleg.card.deadlinePassed');",
      "}",
      "",
      "function runningText(seconds: number, warnAt: number, longAt: number, time = formatElapsed(seconds)): string {",
      "  return resultText(seconds >= longAt ? 'result.deleg.runningLong' : seconds >= warnAt ? 'result.deleg.runningWarn' : 'result.deleg.running', { time });",
      "}",
    ]],
    [114, [
      "function stateText(item: Delegation, withExit = true): string {",
      "  if (item.status === 'running') return runningText(Math.max(0, (Date.now() - Date.parse(item.createdAt)) / 1000), warnSec(item), longSec(item));",
      "  const took = item.completedAt ? (Date.parse(item.completedAt) - Date.parse(item.createdAt)) / 1000 : NaN;",
      "  const exit = withExit && item.mode === 'command' && typeof item.exitCode === 'number' && !(item.exitCode === 0 && item.status === 'completed') ? resultText('result.deleg.exitSuffix', { code: item.exitCode }) : '';",
      "  const label = endedLabel(item.status, item.outcome, applyWaiting(item));",
      "  return `${Number.isFinite(took) && took >= 0 ? resultText('result.deleg.endedTook', { label, time: formatElapsed(Math.max(1, took)) }) : label}${exit}`;",
      "}",
    ]],
    [123, [
      "const correctionPending = (item: Delegation): boolean => item.correctedAt !== undefined && item.correctionDeliveredTurnId === undefined;",
    ]],
    [127, [
      "function waitReason(session: Session, item: Delegation): 'waitMain' | 'waitGroup' {",
      "  const turn = session.turns.find(entry => entry.id === item.turnId);",
      "  const siblingRunning = (session.delegations ?? []).some(other => other.id !== item.id && other.turnId === item.turnId && other.status === 'running' && !other.deliveryCanceled);",
      "  return !siblingRunning && turn && active(turn.status) ? 'waitMain' : 'waitGroup';",
      "}",
      "",
      "function deliveryText(session: Session, item: Delegation): string {",
      "  if (item.status === 'running') return '';",
      "  // 결과 불명으로 알린 뒤 정정이 아직 가지 않았으면 중단 복원이어도 정정 전달 대기로 보인다.",
      "  if (item.status === 'interrupted' && !(item.deliveredTurnId && correctionPending(item))) return resultText('result.deleg.delivery.interrupted');",
      "  // 결과 불명으로 알린 뒤 정정이 아직 가지 않았으면 전달됨이 아니라 정정 전달 대기로 보인다.",
      "  // 정상 전달('결과 전달됨')은 사람이 알 일이 아니라 카드에 적지 않는다.",
      "  if (item.deliveredTurnId) return correctionPending(item) ? resultText('result.deleg.delivery.correctionPending') : '';",
      "  // 지금 대기에 있으면 대기 상태를, 아니면 가장 최근 추가 지시의 상태를 보인다(옛 추가 지시가 거절·보류로 대기에 돌아온 경우 포함).",
      "  const queued = session.queue?.find(entry => entry.delivery?.includes(item.id));",
      "  if (queued) return resultText(queued.state === 'held' ? 'result.deleg.delivery.held' : 'result.deleg.delivery.queued');",
      "  // 도는 요청의 추가 지시로 간 결과는 그 추가 지시 상태대로 보인다(docs/notes/delegation-steer-2026-10-02.md 6번).",
      "  const steered = session.turns.flatMap(turn => turn.steers ?? []).filter(steer => steer.delivery?.includes(item.id)).at(-1);",
      "  if (steered) return steered.status === 'delivered' ? '' : steerStateText(steered.status);",
      "  if (session.turns.some(turn => turn.delivery?.delegationIds.includes(item.id))) return resultText('result.deleg.delivery.sendingTurn');",
      "  if (item.deliveryWait === true) return resultText(`result.deleg.delivery.${waitReason(session, item)}`);",
      "  return resultText('result.deleg.delivery.cancelled');",
      "}",
    ]],
    [154, [
      "export function usageText(usage: TokenUsage): string {",
      "  const cached = usage.cachedInputTokens;",
      "  if (cached == null || cached > usage.inputTokens) return resultText('result.deleg.usage.plain', { input: tokenLabel(usage.inputTokens), output: tokenLabel(usage.outputTokens), outputN: usage.outputTokens });",
      "  const fresh = tokenLabel(Math.max(0, usage.inputTokens - cached));",
      "  return cached > 0 ? resultText('result.deleg.usage.cached', { input: fresh, cached: tokenLabel(cached), output: tokenLabel(usage.outputTokens), outputN: usage.outputTokens })",
      "    : resultText('result.deleg.usage.plain', { input: fresh, output: tokenLabel(usage.outputTokens), outputN: usage.outputTokens });",
      "}",
    ]],
    [163, [
      "export function usageTitle(usage: TokenUsage, unknownCache = ''): string {",
      "  const cached = usage.cachedInputTokens;",
      "  const full = (value: number) => value.toLocaleString(uiLocale());",
      "  const output = resultText('result.deleg.usage.output', { n: full(usage.outputTokens), count: usage.outputTokens });",
      "  // 캐시 칸이 있는데 입력 합계보다 크면 알리지 않은 게 아니라 나눌 수 없는 값이다(docs/notes/turn-progress-placement-2026-10-01.md 6번 B-3).",
      "  if (cached != null && cached > usage.inputTokens) return resultText('result.deleg.usage.noSplit', { input: full(usage.inputTokens), inputN: usage.inputTokens, output });",
      "  if (cached == null) return resultText('result.deleg.usage.inputUnknownCache', { input: full(usage.inputTokens), inputN: usage.inputTokens, extra: unknownCache, output });",
      "  return resultText('result.deleg.usage.split', { input: full(usage.inputTokens), inputN: usage.inputTokens, fresh: full(Math.max(0, usage.inputTokens - cached)), cached: full(cached), output });",
      "}",
    ]],
    [1069, [
      "const steerStateText = (status: Steer['status']): string => resultText(status === 'delivered' ? 'result.deleg.delivery.steerDelivered'",
      "  : status === 'sending' ? 'result.deleg.delivery.sending' : status === 'accepted' ? 'result.deleg.delivery.accepted' : 'result.deleg.delivery.unknown');",
    ]],
  ],
  state: [
    [772, [
      "export function active(status: TurnStatus) {",
      "  return status === 'running' || status === 'waiting-approval' || status === 'stopping';",
      "}",
    ]],
  ],
};

function loadLair(directory) {
  const chunks = {};
  for (const [name, groups] of Object.entries(pinned)) {
    const relative = 'src/renderer/' + name + '.ts';
    const source = fs.readFileSync(path.join(directory, relative), 'utf8').split(/\r?\n/);
    chunks[name] = groups.map(([start, lines]) => {
      const actual = source.slice(start - 1, start - 1 + lines.length);
      assert.equal(actual.length, lines.length, relative);
      lines.forEach((line, i) => assert.equal(actual[i], line, relative + ':' + (start + i)));
      return actual.join('\n');
    });
  }

  // Strip only TypeScript annotations after checking the original lines.
  const script = [...chunks.state, ...chunks.delegation].join('\n')
    .replaceAll('export function ', 'function ')
    .replace("status: Exclude<Delegation['status'], 'running'>", 'status')
    .replace("outcome: Delegation['outcome']", 'outcome')
    .replace("status: Steer['status']", 'status')
    .replace(': { name: string; tag: string }', '')
    .replaceAll(/: (?:TurnStatus|DelayItem|Delegation|Session|TokenUsage|number|string|boolean)\b/g, '')
    .replace(": 'waitMain' | 'waitGroup'", '');
  return new Function('resultText', 'formatElapsed', 'tokenLabel', 'uiLocale', 'Date',
    'delegationLongSeconds', 'delegationWarnAt', script + '\nreturn {' +
    'longSec, warnSec, endedLabel, applyWaiting, splitTag, firstLine, deadlineText, runningText,' +
    'stateText, correctionPending, waitReason, deliveryText, usageText, usageTitle, steerStateText, active};')(
    (key, params) => JSON.stringify({ key, params }) + '\n',
    seconds => Math.round(seconds * 1000), value => value, () => 'en-US',
    { parse: value => Date.parse(value), now: () => now },
    () => hostLong, () => hostWarn);
}

const statuses = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const outcomes = ['none', 'done', 'partial', 'blocked', 'empty', 'unstructured'];
const turns = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const steers = ['delivered', 'sending', 'accepted', 'unknown'];
const ended = ['', ...statuses.slice(1), 'outcome.partial', 'outcome.blocked',
  'outcome.unstructured', 'outcome.empty', 'ended.applyWaiting'];
for (let i = 1; i <= 6; i++) ended[i] = 'ended.' + ended[i];
const deliveries = ['', 'interrupted', 'correctionPending', 'held', 'queued',
  'sending', 'accepted', 'unknown', 'sendingTurn', 'waitMain', 'waitGroup', 'cancelled', 'steerDelivered'];
const lookup = (list, value) => {
  const code = list.indexOf(value);
  assert(code >= 0, 'Unknown code for ' + value);
  return code;
};
const parts = text => text.trimEnd().split('\n').filter(Boolean).map(value => JSON.parse(value));
const key = text => parts(text)[0]?.key ?? '';
const short = (text, prefix) => {
  const label = key(text);
  assert(!label || label.startsWith(prefix), label);
  return label.slice(prefix.length);
};
const delivery = text => lookup(deliveries, short(text, 'result.deleg.delivery.'));
const never = 17280000000000001n;
const millis = value => Number.isFinite(value) ? BigInt(Math.round(value * 1000)) : never;
const wire = (...fields) => fields.map(value => typeof value === 'boolean' ? Number(value) : value).join(' ');
const hex = value => Buffer.from(value).toString('hex') || '-';
const bytes = value => Buffer.byteLength(value);
const lengthPrefixed = values => [values.length, ...values];
const date = value => typeof value === 'number' ? new Date(value).toISOString() : value;
const unpackDate = value => [Number.isFinite(value), Number.isFinite(value) ? value : 0];
const maxZero = delta => delta < 0n ? 0n : delta;
// Seconds conversion can lose a millisecond in the upper part of the time domain.
const large = value => value >= 2n ** 50n || value <= -(2n ** 50n);
let now, hostWarn, hostLong;

function sessionWire(session, item) {
  const ids = new Map();
  const intern = id => {
    if (!ids.has(id)) ids.set(id, ids.size);
    return ids.get(id);
  };
  const delegation = session.delegations ?? [];
  const wait = [
    lengthPrefixed(session.turns.map(turn => intern(turn.id))),
    lengthPrefixed(session.turns.map(turn => lookup(turns, turn.status))),
    lengthPrefixed(delegation.map(other => intern(other.id))),
    lengthPrefixed(delegation.map(other => intern(other.turnId))),
    lengthPrefixed(delegation.map(other => lookup(statuses, other.status))),
    lengthPrefixed(delegation.map(other => Number(Boolean(other.deliveryCanceled)))),
    intern(item.id), intern(item.turnId),
  ].flat();
  const flatten = entries => {
    const flat = [], ends = [];
    for (const entry of entries) {
      flat.push(...(entry.delivery ?? []).map(intern));
      ends.push(flat.length);
    }
    return [...lengthPrefixed(flat), ...lengthPrefixed(ends)];
  };
  const queue = session.queue ?? [];
  const steer = session.turns.flatMap(turn => turn.steers ?? []);
  const deliveryFields = [
    ...lengthPrefixed(queue.map(entry => Number(entry.state === 'held'))), ...flatten(queue),
    ...lengthPrefixed(steer.map(entry => lookup(steers, entry.status))), ...flatten(steer),
    ...lengthPrefixed(session.turns.flatMap(turn => (turn.delivery?.delegationIds ?? []).map(intern))),
  ];
  return { wait, deliveryFields };
}

function check(lair, [op, ...a]) {
  const result = (fields, expected, { exact = expected, largeClock = false, wireOp = op } = {}) =>
    ({ input: wire(wireOp, ...fields), lair: String(expected),
      expected: String(largeClock ? exact : expected), known: largeClock && String(exact) !== String(expected) ? 'KD-1' : null });
  switch (op) {
    case 'split': {
      const { name, tag } = lair.splitTag(a[0]);
      return result([hex(a[0])], wire(bytes(name), tag ? bytes(a[0]) - bytes(tag) : -1));
    }
    case 'line': {
      const first = lair.firstLine(a[0]);
      const start = first ? bytes(a[0]) - bytes(a[0].trimStart()) : 0;
      return result([hex(a[0])], wire(start, start + bytes(first)));
    }
    case 'long': {
      hostLong = a[1];
      return result(a, millis(lair.longSec({ mode: a[0] ? 'command' : 'worker' })));
    }
    case 'warn': {
      const [command, created, warn] = a;
      hostWarn = warn ?? NaN;
      const value = millis(lair.warnSec({ mode: command ? 'command' : 'worker', createdAt: date(created) }));
      const spec = command || created == null || warn == null ? value : maxZero(BigInt(warn) - BigInt(created));
      return result([command, ...unpackDate(created), ...unpackDate(warn)], value, { exact: spec, largeClock: large(spec) });
    }
    case 'ended': {
      const [status, outcome, apply] = a;
      const item = { applyWaiting: apply };
      return result([lookup(statuses, status), lookup(outcomes, outcome) - 1, apply === true],
        lookup(ended, short(lair.endedLabel(status, outcome === 'none' ? undefined : outcome,
          lair.applyWaiting(item)), 'result.deleg.')));
    }
    case 'deadline': {
      const value = key(lair.deadlineText(a[0] === 'inf' ? Infinity : a[0] === null ? NaN : a[0] / 1000));
      return result(unpackDate(a[0]), lookup(['', 'result.deleg.card.deadlineSoon', 'result.deleg.card.deadlinePassed'], value));
    }
    case 'running': {
      const [elapsed, warn, long] = a;
      const got = lair.runningText(Math.max(0, (elapsed ?? NaN) / 1000), (warn ?? Infinity) / 1000,
        (long ?? Infinity) / 1000);
      return result([...unpackDate(elapsed), warn ?? never, long ?? never],
        lookup(['running', 'runningWarn', 'runningLong'], short(got, 'result.deleg.')));
    }
    case 'state': {
      const [item, withExit, clock, long, warn] = a;
      now = clock;
      hostLong = long;
      hostWarn = warn ?? NaN;
      const source = { ...item, createdAt: date(item.createdAt), completedAt: date(item.completedAt) };
      const got = lair.stateText(source, withExit);
      if (item.status === 'running') {
        const elapsed = Number.isFinite(item.createdAt) ? BigInt(now) - BigInt(item.createdAt) : 0n;
        const warnMs = item.mode === 'command' ? 180000n :
          !Number.isFinite(item.createdAt) || warn == null ? never : maxZero(BigInt(warn) - BigInt(item.createdAt));
        const longMs = item.mode === 'command' ? BigInt(long) * 1000n : never;
        const exact = !Number.isFinite(item.createdAt) ? 0 : maxZero(elapsed) >= longMs ? 2 : maxZero(elapsed) >= warnMs ? 1 : 0;
        return result([Number.isFinite(item.createdAt), elapsed, warnMs, longMs],
          lookup(['running', 'runningWarn', 'runningLong'], short(got, 'result.deleg.')),
          { exact, largeClock: [elapsed, warnMs, longMs].some(value => value !== never && large(value)), wireOp: 'running' });
      }
      const [main, exit] = parts(got);
      const took = main.key === 'result.deleg.endedTook';
      const label = took ? short(main.params.label, 'result.deleg.') : main.key.slice('result.deleg.'.length);
      assert(!exit || exit.key === 'result.deleg.exitSuffix');
      const common = [lookup(ended, label)];
      const delta = Number.isFinite(item.completedAt) && Number.isFinite(item.createdAt)
        ? BigInt(item.completedAt) - BigInt(item.createdAt) : -1n;
      return result([lookup(statuses, item.status), lookup(outcomes, item.outcome ?? 'none') - 1,
        item.applyWaiting === true, ...unpackDate(item.createdAt), ...unpackDate(item.completedAt),
        withExit, item.mode === 'command', typeof item.exitCode === 'number', item.exitCode ?? 0],
        wire(...common, took ? main.params.time : -1, Boolean(exit)),
        { exact: wire(...common, delta < 0n ? -1 : delta < 1000n ? 1000 : delta, Boolean(exit)), largeClock: large(delta) });
    }
    case 'correction': {
      const item = a[0];
      return result([item.correctedAt !== undefined, item.correctionDeliveredTurnId !== undefined], Number(lair.correctionPending(item)));
    }
    case 'active': return result([lookup(turns, a[0])], Number(lair.active(a[0])));
    case 'steer': return result([lookup(steers, a[0])], delivery(lair.steerStateText(a[0])));
    case 'delivery':
    case 'wait': {
      const [session, item] = a;
      const fields = sessionWire(session, item);
      if (op === 'wait') return result(fields.wait, lookup(deliveries, lair.waitReason(session, item)));
      return result([lookup(statuses, item.status), Boolean(item.deliveredTurnId),
        item.correctedAt !== undefined, item.correctionDeliveredTurnId !== undefined,
        item.deliveryWait === true, ...fields.deliveryFields, ...fields.wait], delivery(lair.deliveryText(session, item)));
    }
    case 'usage': {
      const usage = a[0];
      const body = parts(lair.usageText(usage))[0];
      const title = short(lair.usageTitle(usage), 'result.deleg.usage.');
      // A plain text with a usable cache count shows the fresh input, not the total.
      const freshPlain = body.key === 'result.deleg.usage.plain'
        && usage.cachedInputTokens != null && usage.cachedInputTokens <= usage.inputTokens;
      return result([usage.inputTokens, usage.cachedInputTokens != null, usage.cachedInputTokens ?? 0],
        wire(freshPlain ? 2 : lookup(['result.deleg.usage.plain', 'result.deleg.usage.cached'], body.key),
          lookup(['noSplit', 'inputUnknownCache', 'split'], title), body.params.input));
    }
    case 'fresh': {
      const [input, cached] = a;
      // usageTitle exposes fresh only in the split branch. The public helper's
      // spec also covers larger cached amounts, where the renderer skips it.
      const title = parts(lair.usageTitle({ inputTokens: input, cachedInputTokens: cached, outputTokens: 0 }))[0];
      const observed = title.params.fresh?.replaceAll(',', '');
      return result(a, observed ?? Math.max(0, input - cached));
    }
    default: throw new Error('Unknown case ' + op);
  }
}

const [directory, fixtures, outputWire] = process.argv.slice(2);
const lair = loadLair(directory);
const cases = JSON.parse(fs.readFileSync(fixtures, 'utf8'));
const answers = cases.map(test => check(lair, test));
fs.writeFileSync(outputWire, answers.map(test => test.input).join('\n') + '\n');
console.log(JSON.stringify(answers));
