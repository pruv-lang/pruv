import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, randomCount] = process.argv.slice(2);
const commit = '85998d42';
const blocks = [
  ["src/logic/records.ts", 4, `export function copiedTurn(turn: { copiedFrom?: unknown; imported?: unknown }): boolean { return Boolean(turn.copiedFrom || turn.imported); }`],
  ["src/backend/plan-approval.ts", 6, `function latestPlanTurn(turns: Turn[]): Turn | undefined {
  for (let index = turns.length - 1; index >= 0; index--) if (turns[index].plan) return turns[index];
  return undefined;
}`],
  ["src/backend/plan-approval.ts", 11, `/** 승인할 수 없는 계획이면 까닭을 던진다: 대기가 아니거나 더 새 계획이 있다. */
export function pendingPlanProblem(session: Pick<Session, 'turns'>, planTurnId: string): void {
  const plan = session.turns.find(item => item.id === planTurnId)?.plan;
  if (!plan) throw new WireError(wire('wireRequests.service.planToApproveMissing'), '승인할 계획을 찾을 수 없어.');
  if (copiedTurn(session.turns.find(item => item.id === planTurnId)!)) throw new WireError(wire('wireRequests.service.planCopiedApproveFromOrigin'), '갈래가 복사해 온 계획은 읽기 전용이야. 승인하려면 원래 대화에서 해 줘.');
  if (plan.status === 'dismissed') throw new WireError(wire('wireRequests.service.planAlreadyDismissed'), '이미 닫은 계획이야.');
  if (plan.status === 'superseded' || latestPlanTurn(session.turns)?.id !== planTurnId) throw new WireError(wire('wireRequests.service.planSuperseded'), '더 새 계획이 생겨 이 계획은 대체됐어. 새 계획을 확인해 줘.');
  if (plan.status !== 'pending') throw new WireError(wire('wireRequests.service.planNotApprovable'), '승인할 수 없는 계획이야.');
}`],
  ["src/logic/answer-language.ts", 6, `export function previousAnswerLanguage(session: Session): EngineLanguage | undefined {
  for (let index = session.turns.length - 1; index >= 0; index--) {
    const applied = session.turns[index].answerLanguage;
    if (applied) return applied.code;
  }
  return undefined;
}`],
  ["src/shared/turn-parts.ts", 47, `export type PlanStatus = 'pending' | 'approved' | 'dismissed' | 'superseded';`],
];

const sources = new Map();
const js = blocks.map(([path, start, expected]) => {
  if (!sources.has(path)) {
    const source = copy ? readFileSync(join(copy, path), 'utf8')
      : execFileSync('git', ['-C', join(homedir(), 'Projects/lair'), 'show', commit + ':' + path],
        { encoding: 'utf8' });
    sources.set(path, source.split(/\r?\n/));
  }
  const actual = sources.get(path);
  const lines = expected.split('\n');
  for (const [offset, line] of lines.entries()) {
    assert.equal(actual[start + offset - 1], line, `${path}:${start + offset}`);
  }
  return actual.slice(start - 1, start - 1 + lines.length).join('\n');
}).join('\n')
  .replace(/^export type PlanStatus.*$/m, '')
  .replaceAll('export function ', 'function ')
  .replace('turn: { copiedFrom?: unknown; imported?: unknown }): boolean', 'turn)')
  .replace('turns: Turn[]): Turn | undefined', 'turns)')
  .replace("session: Pick<Session, 'turns'>, planTurnId: string): void", 'session, planTurnId)')
  .replace('item.id === planTurnId)!', 'item.id === planTurnId)')
  .replace('session: Session): EngineLanguage | undefined', 'session)');

const { copiedTurn, latestPlanTurn, pendingPlanProblem, previousAnswerLanguage } =
  Function('wire', 'WireError', js +
    '\nreturn { copiedTurn, latestPlanTurn, pendingPlanProblem, previousAnswerLanguage };')(
    key => key, class WireError extends Error {});

const statuses = ['pending', 'approved', 'dismissed', 'superseded'];
const reasons = new Map([
  ['planToApproveMissing', 1],
  ['planCopiedApproveFromOrigin', 2],
  ['planAlreadyDismissed', 3],
  ['planSuperseded', 4],
  ['planNotApprovable', 5],
].map(([key, code]) => ['wireRequests.service.' + key, code]));
const fixtures = [];
const reached = new Set();
const hex = value => Buffer.from(value).toString('hex') || '-';
const statusCode = turn => turn.plan ? statuses.indexOf(turn.plan.status) : -1;

function turn(id, status, language = -1, copiedFrom, imported) {
  return { id, plan: status === -1 ? undefined : { status: statuses[status] },
    answerLanguage: language === -1 ? undefined : { code: language }, copiedFrom, imported };
}

function add(turns, requested) {
  const session = { turns };
  let reason = 0;
  try {
    pendingPlanProblem(session, requested);
  } catch (error) {
    reason = reasons.get(error.message);
    assert.notEqual(reason, undefined, error.stack);
  }
  reached.add(reason);
  const input = [hex(requested), turns.length, ...turns.flatMap(t =>
    [hex(t.id), statusCode(t), Number(copiedTurn(t)), t.answerLanguage?.code ?? -1])].join(' ');
  const expected = [turns.indexOf(latestPlanTurn(turns)), reason,
    previousAnswerLanguage(session) ?? -1].join(',');
  fixtures.push({ input, expected });
}

add([], '');
add([turn('', -1, 0), turn('x', -1)], '');
add([turn('x', 0)], 'missing');
add([turn('', 0, 0)], '');
add([turn('한😀', 1, 3)], '한😀');
add([turn('x', 2, -1, {}, false)], 'x');
add([turn('x', 3, -1, '', true)], 'x');
add([turn('x', 2), turn('y', 0)], 'x');
add([turn('x', 3)], 'x');
add([turn('x', 1), turn('y', 0)], 'x');
add([turn('x', -1), turn('x', 0)], 'x');
add([turn('x', 0, 7), turn('x', 1, 9), turn('y', -1)], 'x');
add([turn('x', 0, 0), turn('y', -1)], 'x');
add([turn('é', -1), turn('e\u0301', 0, 2)], 'é');
assert.deepEqual([...reached].sort(), [0, 1, 2, 3, 4, 5]);

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const ids = ['', 'x', 'y', '한😀', 'é', 'e\u0301', ' spaces ', '\0'];
const flags = [undefined, false, 0, '', true, 'source', {}];
for (let i = 0; i < Number(randomCount); i++) {
  const turns = Array.from({ length: pick(25) }, () =>
    turn(ids[pick(ids.length)], pick(5) - 1, pick(4) ? -1 : pick(8),
      flags[pick(flags.length)], flags[pick(flags.length)]));
  add(turns, ids[pick(ids.length)]);
}
process.stdout.write(JSON.stringify(fixtures));
