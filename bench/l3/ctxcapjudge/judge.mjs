import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const sources = [
  ["src/backend/context-cap.ts", `// 긴 대화 맥락 관리 판정(docs/notes/b816-context-management-2026-11-11.md ②·③). 토큰 기준값의 읽기, 마지막 맥락 재기, 단계 판정, 상한 새로 시작 판정을 한곳에 둔다.
// 맥락 재기는 restart-tool.ts 의 restartLengthOf 와 같은 경계 규칙(마지막 새로 시작·같은 자리 압축 뒤)을 쓴다. 서비스 객체는 받지 않는다.
import { AUTO_COMPACT_LEGACY, CONTEXT_CAP_TOKENS, type AutoCompactTokens, type Compaction, type SetAutoCompactBody, type Session, type Turn } from '../shared/contracts';
import { logLine } from './app-log';
import { message } from './requests/common';
import { restartLengthOf } from './restart-tool';

/** 저장값이 없을 때의 자동 압축 기준(15만). */
export const AUTO_COMPACT_DEFAULT_TOKENS: AutoCompactTokens = 150000;

/** 저장값(0 = 사용자가 끔, 없음 = 기본)을 쓰는 값으로. null 이면 자동 압축 끔. */
export function effectiveAutoCompact(stored: AutoCompactTokens | 0 | undefined): AutoCompactTokens | null {
  if (stored === 0) return null;
  return stored ?? AUTO_COMPACT_DEFAULT_TOKENS;
}

/** 옛 값(비율 50·70)과 토큰 기준의 짝(폰·옛 판 연결). 변환은 shared 의 AUTO_COMPACT_LEGACY 표를 이 함수들에서만 읽는다. */
export function autoCompactToPhone(tokens: AutoCompactTokens | null): 50 | 70 | null {
  return tokens === null ? null : AUTO_COMPACT_LEGACY.find(([, value]) => value === tokens)?.[0] ?? AUTO_COMPACT_LEGACY[0][0];
}
export function autoCompactFromPhone(percent: number | null): AutoCompactTokens | null {
  return percent === null ? null : AUTO_COMPACT_LEGACY.find(([key]) => key === percent)?.[1] ?? AUTO_COMPACT_LEGACY[0][1];
}
/** set-auto-compact 요청 본문(새 tokens·옛 percent)을 토큰 기준으로. */
export function autoCompactOfRequest(body: SetAutoCompactBody): AutoCompactTokens | null {
  return 'tokens' in body ? body.tokens : autoCompactFromPhone(body.percent);
}

export type ContextLevel = 'ok' | 'over' | 'cap';
export interface ContextReading { tokens: number; max: number; threshold: number | null; cap: number; level: ContextLevel }

/** 마지막 맥락 토큰의 단계: 상한 이상 cap, 압축 기준 이상 over, 나머지 ok. threshold 가 null 이면 기준 없음. */
export function contextLevel(tokens: number, threshold: number | null): ContextLevel {
  if (tokens >= CONTEXT_CAP_TOKENS) return 'cap';
  return threshold !== null && tokens >= threshold ? 'over' : 'ok';
}

/** 이 대화의 마지막 맥락(토큰·창 크기)과 단계. 실행 정보가 있는 마지막 요청 기준이고(가져온 요청·대기 중 요청은 실행 정보가 없다, B-833), 잰 값이 없으면 null. */
export function contextReading(session: Session, slotOf: (turn: Turn) => string, isUserTurn: (turn: Turn) => boolean, threshold: number | null): ContextReading | null {
  const last = [...session.turns].reverse().find(item => item.execution);
  if (!last) return null;
  const { tokens } = restartLengthOf(session, last, slotOf, isUserTurn);
  if (tokens === undefined) return null;
  const slot = slotOf(last);
  const max = [...session.turns].reverse().find(item => item.execution && slotOf(item) === slot && typeof item.context?.max === 'number')?.context?.max;
  if (max === undefined) return null;
  return { tokens, max, threshold, cap: CONTEXT_CAP_TOKENS, level: contextLevel(tokens, threshold) };
}

/** 이 요청 뒤에 이미 줄였거나 시도했으면(같은 엔진 대화 기준) 참. 늦게 온 끼워 넣기 거절이 대기 처리를 다시 부를 수 있어 다시 하지 않는다. */
export function compactedAlready(session: Session, turn: Turn, threadId: string): boolean {
  const previous = session.compactions?.filter(item => item.kind !== 'summary' && item.threadId === threadId).at(-1);
  return !!previous && (previous.afterTurnId === turn.id || (previous.trigger === 'auto' && previous.status === 'failed'));
}

/** 상한 새로 시작이 서비스에서 빌리는 것만 모은 좁은 deps. */
export interface CapRestartDeps {
  /** 점검·닫힘·저장 오류·실행 중·준비 중·예산 멈춤이면 참. */
  blocked: (session: Session) => boolean;
  slotOf: (turn: Turn) => string;
  isUserTurn: (turn: Turn) => boolean;
  restarting: () => Set<string>;
  begin: (session: Session) => void;
  drain: (session: Session) => void;
  live: (id: string) => Session | undefined;
  isActive: (id: string) => boolean;
}

/** 끝난 요청 뒤 마지막 맥락이 상한 이상이면 기존 새로 시작(요약 인계)으로 새 엔진 대화를 연다. 다음 지시는 없다. 시작했으면 true. */
export function restartAtCap(session: Session, turn: Turn, deps: CapRestartDeps): boolean {
  if (deps.restarting().has(session.id) || deps.blocked(session) || turn.status !== 'completed' || session.turns.at(-1)?.id !== turn.id
    || !contextCapReached(session, turn, deps.slotOf, deps.isUserTurn)) return false;
  return startGuardedRestart(deps, session, () => deps.begin(session), error => logLine('backend', /* i18n-keep: 로그 */ \`맥락 상한 새로 시작을 하지 못했어. \${message(error)}\`));
}

/**
 * 자동 압축이 끝난(완료·실패) 뒤 다음 대기 글 전에 상한을 한 번 판정한다. 자동 압축을 시작한 요청은 끝난 직후 상한 판정을 건너뛰었기 때문이다.
 * 완료면 압축 뒤 토큰(postTokens), 실패면 그 요청의 맥락을 restartLengthOf 가 그대로 읽는다. 압축 기록 하나당 한 번만 부르므로 같은 압축으로 두 번 시작하지 않는다.
 * 시작했으면 true(대기는 새로 시작이 처리한다).
 */
export function restartAfterCompaction(session: Session, record: Compaction, deps: CapRestartDeps): boolean {
  if (record.trigger !== 'auto' || (record.status !== 'completed' && record.status !== 'failed') || session.temporary || session.runAs) return false;
  const last = session.turns.at(-1);
  return !!last && last.id === record.afterTurnId && restartAtCap(session, last, deps);
}

/** 새로 시작을 같은 동기 구간에서 실행 자리를 잡고 시작한다. 시작하지 못하면 fail 만 부르고, 곧바로 끝났으면 대기를 지금 처리한다(요약이 돌면 끝날 때 runSummary 가 처리한다). */
export function startGuardedRestart(deps: Pick<CapRestartDeps, 'restarting' | 'isActive' | 'drain' | 'live'>, session: Session, begin: () => void, fail: (error: unknown) => void): boolean {
  const restarting = deps.restarting();
  restarting.add(session.id);
  let started = false;
  try { begin(); started = true; }
  catch (error) { fail(error); }
  finally { restarting.delete(session.id); }
  if (started && !deps.isActive(session.id)) deps.drain(deps.live(session.id) ?? session);
  return started;
}

/** 끝난 요청 뒤 마지막 맥락이 상한 이상이라 다음 요청 전에 새 엔진 대화로 열어야 하는가(자동 압축을 시작하지 않았을 때만 부른다). */
export function contextCapReached(session: Session, turn: Turn, slotOf: (turn: Turn) => string, isUserTurn: (turn: Turn) => boolean): boolean {
  // restartLengthOf 는 경계(마지막 새로 시작·같은 자리 압축) 뒤 이 슬롯 요청의 마지막 잰 맥락을 쓴다. 이 요청이 마지막이고 execution 이 있고 잰 값이 상한 미만이며
  // 이 요청 자리에서 끝난 기록(경계가 이 요청이면 이 요청 값은 건너뛰고 postTokens 를 쓴다)이 없으면 그 값이 곧 결과라 전체 계산 없이 끝낸다.
  if (turn.execution && typeof turn.context?.tokens === 'number' && turn.context.tokens < CONTEXT_CAP_TOKENS && session.turns.at(-1)?.id === turn.id
    && !session.compactions?.some(item => item.afterTurnId === turn.id && item.status === 'completed')) return false;
  const { tokens } = restartLengthOf(session, turn, slotOf, isUserTurn);
  return tokens !== undefined && tokens >= CONTEXT_CAP_TOKENS;
}
`],
  ["src/shared/context-limits.ts", `/** 문맥 자동 줄이기 기준으로 고를 수 있는 토큰 수(docs/notes/b816-context-management-2026-11-11.md ②). 기본은 15만, 상한 새로 시작은 25만 고정. */
export type AutoCompactTokens = 150000 | 250000;
export const AUTO_COMPACT_TOKENS: readonly AutoCompactTokens[] = [150000, 250000];
export const CONTEXT_CAP_TOKENS = 250000;

/** 옛 판 연결 호환: 옛 칸의 비율 값(50·70)과 토큰 기준의 짝. 이 표 하나로 폰·옛 호스트·옛 손님·동기화 변환을 모두 한다. */
export const AUTO_COMPACT_LEGACY = [[50, 150000], [70, 250000]] as const;
export type AutoCompactLegacyPercent = 50 | 70;

/** Snapshot 의 자동 줄이기 칸. 새 칸(autoCompactTokens)과 옛 판 연결 호환 칸(autoCompact)을 함께 싣는다. */
export interface AutoCompactFields {
  /** 문맥 자동 줄이기 기준(토큰 수). null이면 끔(docs/notes/b816-context-management-2026-11-11.md ②). 옛 호스트 응답에는 없을 수 있다. */
  autoCompactTokens: AutoCompactTokens | null;
  /** 옛 판 연결 호환(50=15만, 70=25만). 옛 손님이 읽고 새 손님은 옛 호스트일 때만 읽는다. */
  autoCompact: 50 | 70 | null;
}

/** set-auto-compact 요청 본문: 새 판은 tokens, 옛 판 연결은 percent. */
export type SetAutoCompactBody = { tokens: AutoCompactTokens | null } | { percent: 50 | 70 | null };
`],
];

const [context, limits] = sources.map(([path, pinned]) => {
  const actual = readFileSync(join(copy, path), 'utf8').split('\n');
  const expected = pinned.split('\n');
  assert.equal(actual.length, expected.length, path);
  expected.forEach((line, i) => assert.equal(actual[i], line, path + ':' + (i + 1)));
  return pinned;
});

let measure;
const exportsList = [
  'CONTEXT_CAP_TOKENS', 'AUTO_COMPACT_LEGACY', 'AUTO_COMPACT_DEFAULT_TOKENS',
  'effectiveAutoCompact', 'autoCompactToPhone', 'autoCompactFromPhone', 'autoCompactOfRequest',
  'contextLevel', 'contextReading', 'compactedAlready', 'restartAtCap', 'restartAfterCompaction',
  'startGuardedRestart', 'contextCapReached',
];
const code = (limits + context).replace(/^import .*\n/gm, '').replace(/^export /gm, '');
const lair = new Function('restartLengthOf', 'logLine', 'message',
  stripTypeScriptTypes(code) + '\nreturn {' + exportsList.join(',') + '};'
)((...args) => measure(...args), () => {}, String);
const cases = [];
const encode = value => {
  if (Array.isArray(value)) return [value.length, ...value.flatMap(encode)];
  if (typeof value === 'string') return [Buffer.from(value).toString('hex') || '-'];
  return [Number(value)];
};
function add(op, args, expected, difference = null) {
  cases.push({input: [op, ...args.flatMap(encode)].join(' '), expected: String(Number(expected ?? -1)), difference});
}

add('context_cap_tokens', [], lair.CONTEXT_CAP_TOKENS);
add('auto_compact_default', [], lair.AUTO_COMPACT_DEFAULT_TOKENS);
lair.AUTO_COMPACT_LEGACY.forEach(([percent, tokens], i) => {
  add('legacy_percent_' + i, [], percent);
  add('legacy_tokens_' + i, [], tokens);
});

const bits = [false, true];
const numbers = [-2, 0, 49, 50, 69, 70, 71, 149999, 150000, 150001, 249999, 250000, 250001];
function numeric(n) {
  for (const has of bits) {
    add('effective', [has, n], lair.effectiveAutoCompact(has ? n : undefined));
    add('to_phone', [has, n], lair.autoCompactToPhone(has ? n : null));
    add('from_phone', [has, n], lair.autoCompactFromPhone(has ? n : null));
    for (const isTokens of bits) {
      const value = has ? n : null;
      add('of_request', [isTokens, has, n], lair.autoCompactOfRequest(isTokens ? {tokens: value} : {percent: value}));
    }
    for (const threshold of [0, 150000, 250000, 250001]) {
      add('context_level', [n, has, threshold], ['ok', 'over', 'cap'].indexOf(lair.contextLevel(n, has ? threshold : null)));
    }
    measure = () => ({tokens: has ? n : undefined});
    add('cap_full', [has, n], lair.contextCapReached({turns: []}, {}, () => '', () => true));
  }
}
numbers.forEach(numeric);

function readTurns(execution, sameSlot, hasMax) {
  // Distinct numeric maxima recover the selected index from the Lair result.
  const turns = execution.map((value, index) => ({
    execution: value ? {} : undefined,
    slot: sameSlot[index] ? '자리🙂' : 'other',
    context: {max: hasMax[index] ? index : 'not numeric'},
  }));
  let seen = -1;
  measure = (_, turn) => { seen = turns.indexOf(turn); return {tokens: undefined}; };
  assert.equal(lair.contextReading({turns}, turn => turn.slot, () => true, null), null);
  add('last_exec', [execution], seen);

  // Anchor the slot independently without introducing a numeric maximum.
  const anchor = {execution: {}, slot: '자리🙂'};
  measure = (_, turn) => {
    assert.equal(turn, anchor);
    return {tokens: 150000};
  };
  const reading = lair.contextReading({turns: [...turns, anchor]}, turn => turn.slot, () => true, 150000);
  if (reading) {
    assert.deepEqual({...reading, max: 0}, {tokens: 150000, max: 0, threshold: 150000, cap: lair.CONTEXT_CAP_TOKENS, level: 'over'});
  }
  add('last_max', [execution, sameSlot, hasMax], reading?.max);
}

function compact(threads, notSummary, after, failed, thread, turn, absent = false) {
  const compactions = threads.map((threadId, i) => ({
    threadId, kind: notSummary[i] ? 'compact' : 'summary', afterTurnId: after[i],
    trigger: failed[i] ? 'auto' : 'manual', status: 'failed',
  }));
  add('compacted_already', [threads, notSummary, after, failed, thread, turn],
    lair.compactedAlready({compactions: absent ? undefined : compactions}, {id: turn}, thread));
}

const flags = n => Array.from({length: 2 ** n}, (_, mask) => Array.from({length: n}, (_, i) => !!(mask & (1 << i))));
function deps(restarting = false, blocked = false) {
  const set = new Set(restarting ? ['session'] : []);
  return {
    restarting: () => set, blocked: () => blocked, slotOf: () => '', isUserTurn: () => true,
    begin: () => {}, isActive: () => true, live: () => undefined, drain: () => assert.fail('unexpected drain'),
  };
}

for (const args of flags(5)) {
  const [restarting, blocked, completed, isLast, capReached] = args;
  const turn = {id: 'turn', status: completed ? 'completed' : 'failed'};
  const session = {id: 'session', turns: isLast ? [turn] : [turn, {id: 'later'}]};
  measure = () => ({tokens: capReached ? 250000 : 249999});
  add('at_cap', args, lair.restartAtCap(session, turn, deps(restarting, blocked)));
}

for (const args of flags(7)) {
  const [auto, complete, failed, temporary, runAs, hasLast, lastIsAfter] = args;
  const last = {id: '끝', status: 'completed'};
  const session = {id: 'session', temporary, runAs: runAs ? 'role' : undefined, turns: hasLast ? [last] : []};
  const record = {trigger: auto ? 'auto' : 'manual', status: complete ? 'completed' : failed ? 'failed' : 'running',
    afterTurnId: lastIsAfter ? last.id : 'other'};
  measure = () => ({tokens: 250000});
  add('after_compaction', args, lair.restartAfterCompaction(session, record, deps()));
}

for (const args of flags(2)) {
  const [started, active] = args;
  const session = {id: 'session'};
  const live = {id: 'session'};
  const fake = deps();
  let drained = 0;
  let failures = 0;
  fake.isActive = () => active;
  fake.live = () => live;
  fake.drain = current => { assert.equal(current, live); drained++; };
  const result = lair.startGuardedRestart(fake, session, () => {
    assert(fake.restarting().has(session.id));
    if (!started) throw new Error('begin failed');
  }, () => { failures++; });
  assert.equal(result, started);
  assert.equal(failures, Number(!started));
  assert.equal(fake.restarting().size, 0);
  add('drain_code', args, drained);
}

function fast(args, tokens, after, completed, id, absent = false) {
  const [exec, hasTokens, isLast] = args;
  const turn = {id, execution: exec ? {} : undefined, context: {tokens: hasTokens ? tokens : undefined}};
  const compactions = after.map((afterTurnId, i) => ({
    afterTurnId, status: completed[i] ? 'completed' : 'failed',
  }));
  const session = {turns: isLast ? [turn] : [turn, {id: id + '!'}], compactions: absent ? undefined : compactions};
  let calls = 0;
  // A full verdict of true distinguishes falling through from early false.
  measure = () => { calls++; return {tokens: 250000}; };
  const reached = lair.contextCapReached(session, turn, () => '', () => true);
  assert.equal(calls, Number(reached));
  add('cap_fast_reject', [exec, hasTokens, tokens, isLast, after, completed, id], !reached);
}

for (const args of flags(3)) {
  for (const tokens of [0, 249999, 250000]) {
    fast(args, tokens, [], [], '끝', true);
    fast(args, tokens, ['끝', '끝', 'other'], [0, 1, 1], '끝');
    fast(args, tokens, ['끝', 'other'], [0, 1], '끝');
  }
}
readTurns([], [], []);
readTurns([0, 1, 1, 0, 1], [1, 1, 1, 1, 0], [1, 1, 1, 1, 1]);
compact([], [], [], [], '줄', '끝', true);
compact(['줄', '줄', '줄'], [1, 1, 0], ['끝', 'other', '끝'], [0, 0, 0], '줄', '끝');
compact(['줄', '다른'], [1, 1], ['other', '끝'], [1, 0], '줄', '끝');
compact(['줄'], [1], ['끝'], [0], '줄', '끝');

// Mismatched columns are a port-only host contract, checked separately.
add('last_max', [[1], [], [1]], -1, 'KD-1');
add('last_max', [[1], [1], []], -1, 'KD-1');
add('compacted_already', [['x'], [], ['y'], [1], 'x', 'y'], false, 'KD-1');
add('compacted_already', [['x'], [1], [], [1], 'x', 'y'], false, 'KD-1');
add('compacted_already', [['x'], [1], ['y'], [], 'x', 'y'], false, 'KD-1');
add('cap_fast_reject', [true, true, 0, true, ['x'], [], 'x'], false, 'KD-1');

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state * n / 2 ** 32);
}
const ids = ['', 'turn', '한글', '🙂', 'a b', 'e\u0301', 'é'];
const id = () => ids[pick(ids.length)];
const bit = () => pick(2);
for (let i = 0; i < Number(count); i++) {
  const n = pick(17);
  const column = f => Array.from({length: n}, f);
  const after = column(id);
  const status = column(bit);
  readTurns(column(bit), column(bit), column(bit));
  compact(column(id), column(bit), after, status, id(), id());
  fast([bit(), bit(), bit()], numbers[pick(numbers.length)], after, status, id());
  if (i % 20 === 0) numeric(pick(300002) - 1);
}

process.stdout.write(JSON.stringify(cases));
