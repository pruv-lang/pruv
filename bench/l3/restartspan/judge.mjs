import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

assert.equal(process.versions.node.split('.')[0], '26');
const [copy, seed, count] = process.argv.slice(2);
const pieces = [
  [
    "src/backend/restart-tool.ts",
    [
      [
        18,
        19,
        [
          "export const RESTART_ASK_DOCUMENT_LIMIT = 20;",
          "export const RESTART_NEXT_LIMIT = 8000;"
        ]
      ],
      [
        21,
        22,
        [
          "export const restartNextOk = (kind: 'batch' | 'new_work' | 'user_asked', next: string): boolean =>",
          "  next.length <= RESTART_NEXT_LIMIT && (next.length > 0 || kind === 'batch');"
        ]
      ],
      [
        24,
        24,
        [
          "export const RESTART_CHAIN_LIMIT = 8;"
        ]
      ],
      [
        26,
        27,
        [
          "export const RESTART_NEW_WORK_TOKENS = 100_000;",
          "export const RESTART_NEW_WORK_REQUESTS = 20;"
        ]
      ],
      [
        30,
        52,
        [
          "export function restartLengthOf(session: Session, turn: Turn, slotOf: (turn: Turn) => string, isUserTurn: (turn: Turn) => boolean): { tokens?: number; requests: number } {",
          "  const slot = slotOf(turn);",
          "  let boundary = -1;",
          "  let boundaryRecord: Compaction | undefined;",
          "  const positions = new Map(session.turns.map((item, index) => [item.id, index]));",
          "  // 기록은 쌓인 순서라, 같은 요청 뒤에 압축과 새로 시작이 함께 있으면 나중 기록이 경계다(감사 1).",
          "  for (const record of session.compactions ?? []) {",
          "    if (record.status !== 'completed' || !record.afterTurnId) continue;",
          "    const restart = record.kind === 'summary' && record.restart !== undefined;",
          "    const compact = record.kind === undefined && threadSlot(record.engine, record.account) === slot;",
          "    if (!restart && !compact) continue;",
          "    const index = positions.get(record.afterTurnId);",
          "    if (index !== undefined && index >= boundary) { boundary = index; boundaryRecord = record; }",
          "  }",
          "  const after = session.turns.slice(boundary + 1).filter(item => item.execution && slotOf(item) === slot);",
          "  let tokens: number | undefined;",
          "  for (let index = after.length - 1; index >= 0; index -= 1) {",
          "    const value = after[index].context?.tokens;",
          "    if (typeof value === 'number') { tokens = value; break; }",
          "  }",
          "  if (tokens === undefined && boundaryRecord?.kind === undefined && typeof boundaryRecord?.postTokens === 'number') tokens = boundaryRecord.postTokens;",
          "  return { ...(tokens !== undefined ? { tokens } : {}), requests: after.filter(item => isUserTurn(item)).length };",
          "}"
        ]
      ]
    ]
  ],
  [
    "src/logic/records.ts",
    [
      [
        7,
        9,
        [
          "export function threadSlot(engine: EngineId, account?: string): string {",
          "  return account ? `${engine}:${account}` : engine;",
          "}"
        ]
      ]
    ]
  ]
];
const [restart, records] = pieces.map(([path, spans]) => {
  const text = copy ? readFileSync(join(copy, path), 'utf8')
    : execFileSync('git', ['-C', join(homedir(), 'Projects/lair'), 'show', '5d1a968f:' + path], { encoding: 'utf8' });
  const lines = text.split(/\r?\n/);
  return spans.map(([first, last, expected]) => {
    const actual = lines.slice(first - 1, last);
    assert.deepEqual(actual, expected, path + ':' + first + '-' + last);
    return actual.join('\n');
  });
});
const length = restart.at(-1);
// The exact boundary prefix with a return exposing its two locals.
const boundary = 'function restartBoundary(session, turn, slotOf) {\n'
  + length.split('\n').slice(1, 14).join('\n')
  + '\nreturn [boundary, (session.compactions ?? []).indexOf(boundaryRecord)];\n}';
const code = [...records, ...restart, boundary].join('\n').replace(/^export /gm, '');
const oracle = runInNewContext(stripTypeScriptTypes(code) + `
  ;({ restartNextOk, restartLengthOf, restartBoundary, threadSlot,
      constants: [RESTART_ASK_DOCUMENT_LIMIT, RESTART_NEXT_LIMIT, RESTART_CHAIN_LIMIT,
                  RESTART_NEW_WORK_TOKENS, RESTART_NEW_WORK_REQUESTS] })
`);

const cases = [];
const add = (input, expected) => cases.push({ input, expected: expected.join(',') });
add('constants', oracle.constants);
for (const [kind, name] of ['batch', 'new_work', 'user_asked'].entries()) {
  for (const next of ['', 'x', ...[7999, 8000, 8001].map(n => 'x'.repeat(n)),
    '😀'.repeat(3999) + 'x', '😀'.repeat(4000), '😀'.repeat(4000) + 'x']) {
    add(`next ${kind} ${next.length}`, [Number(oracle.restartNextOk(name, next))]);
  }
}

const turn = (id, tokens, slot = 0, user = true, execution = {}) =>
  ({ id, context: { tokens }, slot, user, execution });
const record = (afterTurnId, postTokens, options = {}) =>
  ({ afterTurnId, postTokens, status: 'completed', engine: 'codex', ...options });
const restartFields = { kind: 'summary', restart: {} };
const slots = [oracle.threadSlot('codex'), oracle.threadSlot('codex', 'work'), oracle.threadSlot('claude')];
const slotOf = item => slots[item.slot];
const flag = value => Number(Boolean(value));
const number = value => {
  if (typeof value !== 'number') return '_';
  assert(Number.isSafeInteger(value), 'host token count must be an exact integer');
  return String(value);
};
// Preserve JS string identity even for lone surrogates that UTF-8 cannot encode.
function id(value = "") {
  const key = value.isWellFormed() && !value.startsWith("\0") ? value
    : "\0" + Array.from({ length: value.length }, (_, i) =>
      value.charCodeAt(i).toString(16).padStart(4, "0")).join("");
  return "x" + Buffer.from(key, "utf8").toString("hex");
}
const rows = data => data.map(row => row.join(',')).join(';') || '_';

function session(turns, compactions, slot = 0) {
  const data = { turns, compactions };
  const focus = { slot };
  const bounds = oracle.restartBoundary(data, focus, slotOf);
  const measured = oracle.restartLengthOf(data, focus, slotOf, item => item.user);
  const turnRows = turns.map(t => [id(t.id), flag(t.execution), t.slot, number(t.context?.tokens), flag(t.user)]);
  const recRows = (compactions ?? []).map(r => [id(r.afterTurnId), flag(r.status === 'completed'),
    r.kind === undefined ? 0 : r.kind === 'summary' ? 1 : 2, flag(r.restart !== undefined),
    slots.indexOf(oracle.threadSlot(r.engine, r.account)), number(r.postTokens)]);
  add(`span ${slot} ${rows(turnRows)} ${rows(recRows)}`,
      [...bounds, Number(measured.tokens !== undefined), measured.tokens ?? 0, measured.requests]);
}

session([], undefined);
session([], [record('missing', 11)]);
session([turn('a', 0), turn('b', 99, 1), turn('c', 4, 0, true, null)], []);
session([turn('a', 1), turn('b', 2), turn('a', 3), turn('c', 4)], [record('a', 12)]);
const tail = [turn('a', 99), turn('b', undefined), turn('c', '7', 0, false)];
session(tail, [record('a', 17)]);
session(tail, [record('a', 17, restartFields)]);
session(tail, [record('a', 17, restartFields), record('a', 24)]);
session(tail, [record('a', 17), record('a', 24, restartFields)]);
session(tail, [record('b', 20), record('a', 24)]);
session(tail, [record('a', 17, { account: 'work' })]);
session(tail, [record('a', 17, { status: 'pending' })]);
session(tail, [record('a', 17, { kind: 'summary' })]);
session(tail, [record('a', 17, { ...restartFields, engine: 'claude' })]);
session([turn('', 11), ...tail], [record('', 17), record(undefined, 19), record('unknown', 21)]);
session([turn('a', 3), turn('b', 21), turn('c', 0)], [record('a', 99)]);
session([turn('a', 3), turn('b', undefined, 0, false)], [record('b', 0)]);
session([turn("\ud800", 1), turn("\ufffd", 2), turn("\0d800", 3)], [record("\ud800", 25)]);
session([turn("\ud800", 1), turn("\ufffd", 2)], [record("\ud801", 25)]);

let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const take = list => list[rand(list.length)];
const ids = ['', 'a', 'b', 'c', 'é', '😀', 'with spaces', 'x,;'];
const token = () => take([undefined, null, '123', 0, rand(150000)]);
for (let i = 0; i < Number(count); i++) {
  const turns = Array.from({ length: rand(24) }, () =>
    turn(take(ids), token(), rand(3), rand(2) === 1, take([{}, null, false])));
  const compactions = Array.from({ length: rand(16) }, () =>
    record(take([...ids, 'unknown', undefined]), token(), {
      status: take(['completed', 'completed', 'pending', 'failed']),
      engine: take(['codex', 'claude']),
      account: take([undefined, '', 'work']),
      kind: take([undefined, undefined, 'summary', 'other']),
      restart: take([undefined, null, {}]),
    }));
  session(turns, rand(8) ? compactions : undefined, rand(3));
}
console.log(JSON.stringify(cases));
