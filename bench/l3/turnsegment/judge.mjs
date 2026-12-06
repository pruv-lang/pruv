import assert from 'node:assert/strict';
import fs from 'node:fs';

const [sourcePath, seed, randomCount] = process.argv.slice(2);
const source = fs.readFileSync(sourcePath, 'utf8').split(/\r?\n/);
const pinned = [
  [15, [
    "const SEGMENT_MS = DEFAULT_BUDGET.timeMinutes * 60_000;",
  ]],
  [60, [
    "export class TurnSegments {",
    "  private readonly segments = new Map<string, Segment>();",
    "",
    "  constructor(private readonly now: () => number) {}",
    "",
    "  /** 차례가 실제로 돌기 시작했다. 시간 한도에 닿으면 onTimeLimit 을 한 번 부른다(이미 거절로 알렸으면 부르지 않는다). */",
    "  begin(sessionId: string, turnId: string, onTimeLimit: () => void): void {",
    "    this.drop(turnId);",
    "    // 대화마다 끊긴 기록은 최신 하나만 둔다: 이어 가기 판정(take)을 거치지 않은 옛 끊긴 기록은 새 차례가 시작될 때 지운다.",
    "    for (const [otherId, other] of [...this.segments]) if (other.sessionId === sessionId && other.ended && !other.timer) this.drop(otherId);",
    "    const segment: Segment = { sessionId, startedAt: this.now(), delegations: 0, ended: false, noticed: false };",
    "    segment.timer = setTimeout(() => {",
    "      segment.timer = undefined;",
    "      if (this.segments.get(turnId) !== segment || segment.noticed) return;",
    "      segment.noticed = true;",
    "      segment.ended = true;",
    "      onTimeLimit();",
    "    }, SEGMENT_MS);",
    "    this.segments.set(turnId, segment);",
    "  }",
    "",
    "  /** 이 차례가 한도(시간 또는 위임 수)에 닿았는가. 닿았으면 끊긴 차례로 표시한다. 시작하지 않은 차례(옛 차례)는 늘 거짓. */",
    "  over(turnId: string): boolean {",
    "    const segment = this.segments.get(turnId);",
    "    if (!segment) return false;",
    "    if (!segment.ended && (this.now() - segment.startedAt >= SEGMENT_MS || segment.delegations >= DEFAULT_BUDGET.delegations)) segment.ended = true;",
    "    return segment.ended;",
    "  }",
    "",
    "  /** 새 위임·명령 위임을 거절해 모델이 끝내라는 말을 들었다. */",
    "  refused(turnId: string): void {",
    "    const segment = this.segments.get(turnId);",
    "    if (segment) segment.noticed = true;",
    "  }",
    "",
    "  /** 새 위임·명령 위임이 예산 차감을 통과했다. */",
    "  counted(turnId: string): void {",
    "    const segment = this.segments.get(turnId);",
    "    if (segment) segment.delegations += 1;",
    "  }",
    "",
    "  /** 차례의 실행이 끝났다: 타이머를 풀고, 끊기지 않은 차례의 기록은 지운다. 끊긴 차례의 표시는 이어 가기 판정(take)까지 남는다. */",
    "  release(turnId: string): void {",
    "    const segment = this.segments.get(turnId);",
    "    if (!segment) return;",
    "    clearTimeout(segment.timer);",
    "    segment.timer = undefined;",
    "    if (!segment.ended) this.segments.delete(turnId);",
    "  }",
    "",
    "  /** 끊긴 차례인지 한 번만 알려 주고 기록을 지운다(이어 가기 판정이 부른다). */",
    "  take(turnId: string): boolean {",
    "    const segment = this.segments.get(turnId);",
    "    this.drop(turnId);",
    "    return segment?.ended === true;",
    "  }",
    "",
    "  /** 대화가 지워졌거나 사용자가 멈췄다: 그 대화의 기록을 모두 지워 이어 가기를 하지 않게 한다. */",
    "  forget(sessionId: string): void {",
    "    for (const [turnId, segment] of [...this.segments]) if (segment.sessionId === sessionId) this.drop(turnId);",
    "  }",
    "",
    "  /** 앱 종료. */",
    "  dispose(): void {",
    "    for (const turnId of [...this.segments.keys()]) this.drop(turnId);",
    "  }",
    "",
    "  private drop(turnId: string): void {",
    "    clearTimeout(this.segments.get(turnId)?.timer);",
    "    this.segments.delete(turnId);",
    "  }",
    "}",
  ]],
  [147, [
    "export function sendSegmentNotice<Active>(deps: SegmentNoticeDeps<Active>, sessionId: string, turnId: string, engineLanguageOf: (session: Session) => InstructionLanguage): void {",
    "  try {",
    "    const session = deps.session(sessionId);",
    "    if (!session || deps.closing()) return;",
    "    const target = deps.steerTarget(session);",
    "    if (!target || target.turn.id !== turnId) return;",
    "    // Claude 는 원 요청 포함 받는 개수에 한도가 있다. 기록에 없는 이 알림 한 개를 더해도 넘지 않을 때만 보낸다(delivery-batch.ts steerDeliveries 와 같은 셈).",
    "    if ((target.turn.execution?.engine ?? 'codex') === 'claude' && (target.turn.steers?.length ?? 0) + 2 > CLAUDE_SENT_LIMIT) return;",
    "    const language = engineLanguageOf(session);",
    "    deps.deliverSteer(session, target.turn, randomUUID(), engineText(SEGMENT_TEXT.notice, language)(limitLabel(language)), target.active);",
    "  } catch { /* 알림은 덧붙임이다. 못 보내도 다음 delegate 거절이 같은 뜻을 전한다. */ }",
    "}",
  ]],
  [166, [
    "export function startSegmentContinue(deps: AutoContinueDeps, busy: boolean, session: Session, turn: Turn, ended: boolean): boolean {",
    "  if (!ended || busy) return false;",
    "  const exec = turn.execution;",
    "  if (turn.status !== 'completed' || !exec || exec.mode === 'plan') return false;",
    "  if (turn.copiedFrom || turn.imported || session.temporary || session.runAs || deps.unavailable()) return false;",
    "  if (session.turns.at(-1)?.id !== turn.id) return false;",
    "  if (!exec.requestScoped && (deps.currentEngine(session) !== exec.engine || (session.mode ?? 'execute') !== (exec.mode ?? 'execute'))) return false;",
    "  // 예산: 사용자가 끝냈거나 멈췄거나 교체돼 열려 있지 않으면, 사용자가 차례를 멈췄다는 표시(stopped)가 있으면 잇지 않는다.",
    "  if (turn.budget) {",
    "    const budget = deps.budget(turn.budget);",
    "    if (!budget || budget.state !== 'open' || budget.autoContinue?.stopped) return false;",
    "  }",
    "  if (waitingReason(deps, session, turn)) return false;",
    "  void deps.start(session, segmentTurnSpec(turn)).catch(error => {",
    "    deps.log(/* i18n-keep: 앱 로그 줄 */ `묶음 이어가기를 시작하지 못했어. ${error instanceof Error ? error.message : String(error)}`);",
    "  });",
    "  return true;",
    "}",
  ]],
  [186, [
    "export function segmentTurnSpec(turn: Turn): TurnStartSpec {",
    "  const exec = turn.execution!;",
    "  const language = turn.answerLanguage?.code === 'ko' ? 'ko' : 'en';",
    "  return { id: randomUUID(), text: engineText(SEGMENT_TEXT.resume, language), attachments: [], aiWritten: true,",
    "    // 회차 0 의 autoContinue: 화면이 기존 자동 이어 가기 줄처럼 한 줄 표시를 그린다(회차 0 = 묶음 끊김 이어 가기). 접수 직전 카드 재확인(round > 0 만)은 받지 않는다.",
    "    autoContinue: { of: turn.id, round: 0, from: turn.id, ...(turn.answerLanguage ? { answerLanguage: structuredClone(turn.answerLanguage) } : {}) },",
    "    ...(turn.budget ? { budget: { ...turn.budget } } : {}),",
    "    ...(turn.sentFrom ? { sentFrom: structuredClone(turn.sentFrom) } : {}),",
    "    ...(exec.requestScoped ? { execution: { engine: exec.engine, model: exec.model, ...(exec.effort ? { effort: exec.effort } : {}), ...(exec.account ? { account: exec.account.id } : {}), mode: 'execute' as const },",
    "      ...(exec.mode ? { mode: exec.mode } : {}) } : {}),",
    "    ...(turn.noParentReport ? { noParentReport: true as const } : {}) };",
    "}",
  ]],
];
function checked([start, expected]) {
  const actual = source.slice(start - 1, start - 1 + expected.length);
  actual.forEach((line, i) => assert.equal(line, expected[i], 'Lair line ' + (start + i)));
  assert.equal(actual.length, expected.length);
  return actual.join('\n');
}

const [duration, classSource, noticeSource, continueSource, specSource] = pinned.map(checked);
const segmentsJs = classSource
  .replace('export class', 'class')
  .replace('private readonly segments = new Map<string, Segment>()', 'segments = new Map()')
  .replace('constructor(private readonly now: () => number) {}', 'constructor(now) { this.now = now; }')
  .replace('private drop', 'drop')
  .replaceAll(': () => void', '')
  .replaceAll(': string', '')
  .replaceAll(/: (void|boolean)(?= \{)/g, '')
  .replace('const segment: Segment', 'const segment');
const noticeJs = noticeSource.replace(/^export function .+ \{/, 'function sendSegmentNotice(deps, sessionId, turnId, engineLanguageOf) {');
let gate = 0;
const continueJs = continueSource
  .replace(/^export function .+ \{/, 'function startSegmentContinue(deps, busy, session, turn, ended) {')
  .replaceAll('return false;', () => 'return ' + (++gate) + ';')
  .replace('return true;', 'return 0;');
assert.equal(gate, 7);
const specJs = specSource
  .replace(/^export function .+ \{/, 'function segmentTurnSpec(turn) {')
  .replace('turn.execution!', 'turn.execution')
  .replaceAll(' as const', '');
const loadLair = new Function('setTimeout', 'clearTimeout', [
  'const DEFAULT_BUDGET = { timeMinutes: 120, delegations: 24 };',
  'const CLAUDE_SENT_LIMIT = 32;',
  'const randomUUID = () => "uuid";',
  'const engineText = (_entry, language) => _entry === "notice" ? () => language : language;',
  'const SEGMENT_TEXT = { notice: "notice", resume: "resume" };',
  'const limitLabel = () => "limit";',
  'const waitingReason = deps => deps.waiting;',
  duration, segmentsJs, noticeJs, continueJs, specJs,
  'return {TurnSegments, sendSegmentNotice, startSegmentContinue, segmentTurnSpec};',
].join('\n'));

function stateCase(wire) {
  const dropped = [], timers = new Map(), handles = new WeakMap();
  let now = 0, next = 0, notified = false;
  const {TurnSegments} = loadLair((callback, delay) => {
    assert.equal(delay, 7200000);
    timers.set(++next, callback);
    return next;
  }, id => { if (id !== undefined) dropped.push(id); });
  const state = new TurnSegments(() => now);
  const codes = [];
  for (const op of wire.split(';')) {
    const [command, first, second, third] = op.split(' ');
    let code = 0;
    switch (command) {
      case 'B':
        now = Number(third);
        state.begin(first, second, () => { notified = true; });
        handles.set(state.segments.get(second), next);
        code = next;
        break;
      case 'F':
        notified = false;
        timers.get(Number(second))?.();
        code = Number(notified);
        break;
      case 'O': now = Number(second); code = Number(state.over(first)); break;
      case 'C': state.counted(first); break;
      case 'R': state.refused(first); break;
      case 'L': state.release(first); break;
      case 'T': code = Number(state.take(first)); break;
      case 'G': state.forget(first); break;
      case 'D': state.dispose(); break;
      default: throw new Error(command);
    }
    codes.push(code);
  }
  const rows = [...state.segments].map(([turn, s]) =>
    [s.sessionId, turn, s.startedAt, s.delegations, +s.ended, +s.noticed, +(s.timer !== undefined), handles.get(s)].join(','));
  return [codes.join(','), rows.join(';'), dropped.join(',')].join('|');
}

const {sendSegmentNotice, startSegmentContinue, segmentTurnSpec} = loadLair();
function noticeCase([sessionExists, closing, target, matches, engine, steers]) {
  let sent = false;
  sendSegmentNotice({
    session: () => sessionExists ? {} : undefined,
    closing: () => Boolean(closing),
    steerTarget: () => target ? {turn: {id: matches ? 't' : 'other',
      execution: engine ? {engine: engine === 1 ? 'claude' : 'codex'} : undefined,
      steers: {length: steers}}} : undefined,
    deliverSteer: () => { sent = true; },
  }, 's', 't', () => 'en');
  return Number(sent);
}

function continueCase(flags) {
  const [ended, busy, completed, hasExecution, plan, copied, imported, temporary, runAs,
    unavailable, lastTurn, requestScoped, engineSame, modeSame, hasBudget, budgetFound,
    budgetOpen, budgetStopped, waiting] = flags;
  const turn = {id: 't', status: completed ? 'completed' : 'failed',
    execution: hasExecution ? {engine: 'codex', mode: plan ? 'plan' : undefined, requestScoped} : undefined,
    copiedFrom: copied, imported, budget: hasBudget ? {} : undefined};
  const session = {temporary, runAs, turns: lastTurn ? [turn] : [turn, {id: 'other'}],
    mode: modeSame ? undefined : 'plan'};
  let started = false;
  const code = startSegmentContinue({
    unavailable: () => unavailable,
    currentEngine: () => engineSame ? 'codex' : 'claude',
    budget: () => budgetFound ? {state: budgetOpen ? 'open' : 'closed',
      autoContinue: {stopped: budgetStopped}} : undefined,
    waiting,
    start: () => { started = true; return Promise.resolve(); },
  }, busy, session, turn, ended);
  assert.equal(started, code === 0);
  return code;
}

function specCase([ko, budget, sentFrom, scoped, effort, account, mode, noParentReport]) {
  const spec = segmentTurnSpec({
    id: 't', answerLanguage: ko ? {code: 'ko'} : undefined,
    budget: budget ? {} : undefined, sentFrom: sentFrom ? {} : undefined, noParentReport,
    execution: {requestScoped: scoped, engine: 'codex', model: 'fixture',
      effort: effort ? 'high' : undefined, account: account ? {id: 'fixture'} : undefined,
      mode: mode ? 'plan' : undefined},
  });
  if (spec.execution) assert.equal(spec.execution.mode, 'execute');
  return [spec.text !== 'ko', 'budget' in spec, 'sentFrom' in spec, 'execution' in spec,
    'effort' in (spec.execution ?? {}), 'account' in (spec.execution ?? {}),
    'mode' in spec, 'noParentReport' in spec].reduce((code, bit, i) => code + (bit << i), 0);
}

function emit(kind, value, wire) {
  console.log([kind, value, wire].join('\t'));
}
const state = (wire, kind = 'boundary') => emit(kind, stateCase(wire), wire);
function flags(kind, type, values) {
  const expected = {N: noticeCase, K: continueCase, S: specCase}[type](values);
  emit(kind, expected, [type, ...values].join(' '));
}

for (const t of [-1, 0, 7199999, 7200000, 7200001]) state('B s a 0;O a ' + t);
for (const n of [0, 23, 24, 25]) state('B s a 0;' + 'C a;'.repeat(n) + 'O a 0');
for (const wire of [
  'O a 0;C a;R a;L a;T a;G s;D',
  'B s a 0;B q b 1;B s a 2;F a 1;F a 3',
  'B s a 0;O a 7200000;B s b 1',
  'B s a 0;O a 7200000;L a;B q b 1',
  'B s a 0;O a 7200000;L a;B s b 1',
  'B s a 0;R a;F a 1;O a 0',
  'B s a 0;L a;F a 1',
  'B s a 0;O a 7200000;L a;F a 1;T a;T a',
  'B s a 0;F a 1;F a 1;T a;T a',
  'B s a 0;T a;F a 1',
  'B s a 0;B q b 1;B s c 2;G s',
  'B s a 0;B q b 1;B s c 2;D;F c 3',
]) state(wire);

for (let mask = 0; mask < 16; mask++) {
  const bits = Array.from({length: 4}, (_, i) => mask >> i & 1);
  for (let engine = 0; engine < 3; engine++) {
    for (let steers = 29; steers <= 33; steers++) flags('notice', 'N', [...bits, engine, steers]);
  }
}
const good = [1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1, 1, 1, 1, 0, 0];
const failures = [[0, 1], [2, 3, 4], [5, 6, 7, 8, 9], [10], [12, 13], [15, 16, 17], [18]];
function toggle(...indices) {
  return good.map((value, i) => value ^ Number(indices.includes(i)));
}
flags('continue', 'K', good);
for (const group of failures) for (const index of group) flags('continue', 'K', toggle(index));
for (let i = 0; i < failures.length; i++) {
  for (let j = i + 1; j < failures.length; j++) {
    flags('continue', 'K', toggle(failures[i][0], failures[j][0]));
  }
}
flags('continue', 'K', toggle(11, 12, 13));
flags('continue', 'K', toggle(14, 15, 16, 17));
for (let mask = 0; mask < 256; mask++) {
  flags('spec', 'S', Array.from({length: 8}, (_, i) => mask >> i & 1));
}

let rng = Number(seed) >>> 0;
function pick(n) {
  rng = (Math.imul(1664525, rng) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
for (let i = 0; i < Number(randomCount); i++) {
  if (i % 3 === 0) {
    flags('random', 'K', good.map(value => value ^ Number(pick(5) === 0)));
    continue;
  }
  const ops = [], armed = [];
  for (let j = pick(40) + 1; j > 0; j--) {
    const turn = 't' + pick(5), session = 's' + pick(3);
    const ms = [-1, 0, 1, 7199999, 7200000, 7200001][pick(6)];
    switch (pick(13)) {
      case 0: case 1: case 2: ops.push(['B', session, turn, ms]); armed.push(turn); break;
      case 3: case 4: ops.push(['O', turn, ms]); break;
      case 5: case 6: ops.push(['C', turn]); break;
      case 7: ops.push(['R', turn]); break;
      case 8: ops.push(['L', turn]); break;
      case 9: ops.push(['T', turn]); break;
      case 10: ops.push(['G', session]); break;
      case 11: ops.push(['D']); break;
      case 12: {
        const index = pick(armed.length + 1);
        ops.push(['F', armed[index] ?? turn, index + 1]);
        break;
      }
    }
  }
  state(ops.map(op => op.join(' ')).join(';'), 'random');
}

for (const [size, label] of [[64, 'sequence M'], [1024, 'sequence L'], [1024, 'forget L']]) {
  const begin = Array.from({length: size}, (_, i) => 'B s' + (i % 4) + ' t' + i + ' 0');
  const ops = label === 'forget L' ? [...begin, 'G s0'] : begin.flatMap((op, i) =>
    [op, 'C t' + i, 'O t' + i + ' 7199999']);
  emit('smoke', label, ops.join(';'));
}
emit('smoke', 'over tiny', 'B s t 0;O t 7200000');
