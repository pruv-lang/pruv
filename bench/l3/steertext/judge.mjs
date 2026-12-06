import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact ec8f9b03 source lines of src/remote/phone-delegation.ts (escapes keep the Korean text).
const excerpts = [
  ["src/remote/phone-delegation.ts", 54, [
    "export const DELEGATION_STEER_PAGE_CHARS = 32 * 1024;",
  ]],
  ["src/remote/phone-delegation.ts", 56, [
    "const isHighSurrogate = (code: number): boolean => code >= 0xd800 && code <= 0xdbff;",
    "const isLowSurrogate = (code: number): boolean => code >= 0xdc00 && code <= 0xdfff;",
  ]],
  ["src/remote/phone-delegation.ts", 64, [
    "export async function delegationSteerText(args: { sessionId: string; turnId: string; steerId: string; offset?: number }, host: Pick<DelegationApplyHost, 'view'>): Promise<Json> {",
    "  const result = await host.view({ kind: 'delegation-steer-text', sessionId: args.sessionId, turnId: args.turnId, steerId: args.steerId }) as DelegationSteerText;",
    "  const full = result.text;",
    "  let start = Math.min(args.offset ?? 0, full.length);",
    "  if (start > 0 && start < full.length && isLowSurrogate(full.charCodeAt(start)) && isHighSurrogate(full.charCodeAt(start - 1))) start -= 1;",
    "  let end = Math.min(start + DELEGATION_STEER_PAGE_CHARS, full.length);",
    "  if (end < full.length && isHighSurrogate(full.charCodeAt(end - 1)) && isLowSurrogate(full.charCodeAt(end))) end -= 1;",
    "  const out: Json = { text: full.slice(start, end), blocks: result.blocks, offset: start };",
    "  if (end < full.length) out.nextOffset = end;",
    "  if (result.missing) out.missing = true;",
    "  if (result.estimated) out.estimated = true;",
    "  return out;",
    "}",
  ]],
  ["src/remote/phone-delegation.ts", 105, [
    "export async function delegationDirect(args: DelegationDirectArgs, host: DelegationDirectHost): Promise<Json> {",
    "  const snapshot = await host.change('delegate-direct', { sessionId: args.sessionId, clientRequestId: args.clientRequestId, task: args.task,",
    "    ...(args.target !== undefined ? { target: args.target } : {}), ...(args.role !== undefined ? { role: args.role } : {}), ...(args.mode !== undefined ? { mode: args.mode } : {}),",
    "    ...(args.folder !== undefined ? { folder: args.folder } : {}), ...(args.timeoutMinutes !== undefined ? { timeoutMinutes: args.timeoutMinutes } : {}),",
    "    ...(args.continue !== undefined ? { continue: args.continue } : {}) }) as Snapshot;",
    "  const session = snapshot?.session;",
    "  const found = session && session.id === args.sessionId ? (session.delegations ?? []).find(item => item.direct?.clientRequestId === args.clientRequestId) : undefined;",
    "  if (!found) throw host.lost();",
    "  return { sessionId: args.sessionId, clientRequestId: args.clientRequestId, delegationId: found.id, delegation: delegationOf(found, host.contract) };",
    "}",
  ]],
  ["src/remote/phone-delegation.ts", 117, [
    "const retryTails = new Map<string, Promise<unknown>>();",
  ]],
  ["src/remote/phone-delegation.ts", 125, [
    "export async function delegationRetry(args: { sessionId: string; delegationId: string }, host: DelegationDirectHost): Promise<Json> {",
    "  const key = JSON.stringify([args.sessionId, args.delegationId]);",
    "  const run = async (): Promise<Json> => {",
    "    const before = new Set(await host.delegationIds(args.sessionId));",
    "    const snapshot = await host.change('delegation-retry', { sessionId: args.sessionId, delegationId: args.delegationId }) as Snapshot;",
    "    const session = snapshot?.session;",
    "    const list = session && session.id === args.sessionId ? session.delegations ?? [] : [];",
    "    const source = list.find(item => item.id === args.delegationId);",
    "    if (!source) throw host.lost();",
    "    if (source.pendingApproval) throw host.waiting();",
    "    const origin = source.retryOf ?? source.id;",
    "    const fresh = list.filter(item => !before.has(item.id) && (item.retryOf ?? item.id) === origin);",
    "    if (fresh.length !== 1) throw host.lost();",
    "    const created = fresh[0];",
    "    return { sessionId: args.sessionId, sourceDelegationId: args.delegationId, delegationId: created.id, delegation: delegationOf(created, host.contract) };",
    "  };",
    "  const previous = retryTails.get(key);",
    "  const turn = (previous ?? Promise.resolve()).catch(() => undefined).then(run);",
    "  retryTails.set(key, turn);",
    "  try { return await turn; }",
    "  finally { if (retryTails.get(key) === turn) retryTails.delete(key); }",
    "}",
  ]],
];

const sourceLines = readFileSync(joinPath(lair, 'src/remote/phone-delegation.ts'), 'utf8').split(/\r?\n/);
const pieces = new Map(excerpts.map(([file, first, lines]) => {
  lines.forEach((line, i) => assert.equal(sourceLines[first - 1 + i], line, file + ':' + (first + i)));
  return [first, lines.join('\n')];
}));
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

// Host facts are fakes: delegationOf keeps the record (the judge maps it back to its index), lost / waiting are tagged errors.
const order = [54, 56, 64, 105, 117, 125];
const code = order.map(first => pieces.get(first)).join('\n').replace(/^export /gm, '');
const L = new Function('delegationOf',
  strip(code) + '\nreturn { DELEGATION_STEER_PAGE_CHARS, delegationSteerText, delegationDirect, delegationRetry };')((item) => ({ item }));
assert.equal(L.DELEGATION_STEER_PAGE_CHARS, 32768);
const rootText = readFileSync(new URL('./root.pruv', import.meta.url), 'utf8');
assert.ok(rootText.includes('return 32768;'));

const lost = () => Object.assign(new Error('lost'), { tag: 'lost' });
const waiting = () => Object.assign(new Error('waiting'), { tag: 'waiting' });

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const row = (...values) => values.join('\t');
const flag = x => x ? 1 : 0;
const csv = list => list.length ? list.join(',') : '-';

let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];

// delegationSteerText: texts are well formed (a lone surrogate cannot be a UTF-8 str: LMAPKJ-C1, KD-3); the host maps
// a negative or fractional offset (KD-1), so offsets here are nonnegative integers.
async function pageCase(label, text, offset) {
  assert.ok(text.isWellFormed(), label);
  const view = { text, blocks: [{ k: label }], missing: false };
  const out = await L.delegationSteerText({ sessionId: 's', turnId: 't', steerId: 'x', offset }, { view: async () => view });
  const bytes = Buffer.from(text);
  const expected = { text: out.text, offset: out.offset, next: out.nextOffset ?? -1 };
  add(label, row('G', hex(text), offset), expected, field => {
    const [sb, eb, su, nu] = field.split(',').map(Number);
    return { text: bytes.subarray(sb, eb).toString(), offset: su, next: nu };
  });
}
const astral = ['\u{1f600}', '\u{10000}', '\u{10ffff}', '\u{2f800}'];
const bmp = ['a', 'Z', ' ', '\n', 'é', '中', '한', '￿', 'ࠀ'];
const unitsOf = text => text.length;
function build(parts, target) {
  let text = '';
  while (text.length < target) text += pick(parts);
  return text;
}
await pageCase('empty', '', 0);
await pageCase('empty offset', '', 5);
await pageCase('one', 'a', 0);
await pageCase('one past', 'a', 1);
await pageCase('one far', 'a', 100000);
for (const unit of ['a', 'é', '中', '\u{1f600}']) {
  for (const n of [1, 2, 3, 16383, 16384, 16385, 32767, 32768, 32769, 32770, 65535, 65536, 65537]) {
    const text = unit.repeat(n);
    for (const offset of [0, 1, 2, 3, 32767, 32768, 32769, n - 1, n, n + 1, 65536]) if (offset >= 0) await pageCase(`${unit.codePointAt(0).toString(16)}x${n}@${offset}`, text, offset);
  }
}
// a pair straddling the page end and the offset (one ASCII unit shifts the pair by one)
for (const lead of [0, 1]) {
  const text = 'a'.repeat(32767 + lead) + '\u{1f600}' + 'b'.repeat(40);
  for (const offset of [0, 32766, 32767, 32768, 32769, 32770, 65535, 65536, 65537]) await pageCase(`straddle${lead}@${offset}`, text, offset);
  const text2 = 'a'.repeat(32766 + lead) + '\u{1f600}'.repeat(3) + 'b'.repeat(40);
  for (const offset of [32765, 32766, 32767, 32768, 32769, 32770, 32771, 32772, 65534, 65535, 65536]) await pageCase(`straddle2-${lead}@${offset}`, text2, offset);
}
// the second page starts at the first page's nextOffset, and every page after it
{
  const text = build([...bmp, ...astral, 'x', 'y'], 120000);
  let offset = 0;
  for (let n = 0; n < 6; n++) {
    await pageCase('chain/' + n, text, offset);
    const out = await L.delegationSteerText({ sessionId: 's', turnId: 't', steerId: 'x', offset }, { view: async () => ({ text, blocks: [] }) });
    if (out.nextOffset === undefined) break;
    offset = out.nextOffset;
  }
}
for (let i = 0; i < Number(count); i++) {
  const text = build(pick([bmp, astral, [...bmp, ...astral], ['a', ...astral], ['a']]), pick([0, 5, 100, 32000, 32768, 33000, 70000]));
  const total = unitsOf(text);
  await pageCase('random page/' + i, text, pick([0, next() % (total + 3), Math.max(0, total - 1 - next() % 3), 32767, 32768, 32769, total, total + next() % 5, 2 ** 31]));
}

// delegationDirect: the new record is the one whose direct.clientRequestId matches in the returned session, else lost.
async function directCase(label, list, sessionId, snapshotSession, requestId) {
  const snapshot = { session: snapshotSession === null ? undefined : { id: snapshotSession, delegations: list } };
  const host = { change: async () => snapshot, contract: 1, lost, waiting };
  let expected;
  try {
    const result = await L.delegationDirect({ sessionId, clientRequestId: requestId, task: 't' }, host);
    expected = list.indexOf(result.delegation.item);
  } catch (error) {
    assert.equal(error.tag, 'lost');
    expected = -1;
  }
  const flags = snapshotSession === sessionId ? (list ?? []).map(item => flag(item.direct?.clientRequestId === requestId)) : [];
  add(label, row('D', csv(flags)), expected, Number);
}
for (const [i, list] of [[0, []], [1, [{ id: 'a' }]], [2, [{ id: 'a', direct: { clientRequestId: 'r' } }]],
  [3, [{ id: 'a', direct: { clientRequestId: 'q' } }, { id: 'b', direct: { clientRequestId: 'r' } }]],
  [4, [{ id: 'a', direct: { clientRequestId: 'r' } }, { id: 'b', direct: { clientRequestId: 'r' } }]],
  [5, [{ id: 'a', direct: {} }, { id: 'b' }, { id: 'c', direct: { clientRequestId: 'r' } }]]]) {
  await directCase('direct/' + i, list, 's', 's', 'r');
  await directCase('direct other session/' + i, list, 's', 'z', 'r');
}
await directCase('direct no session', [], 's', null, 'r');
for (let i = 0; i < Number(count); i++) {
  const list = Array.from({ length: next() % 7 }, (_, k) => ({ id: 'd' + k, ...(next() % 3 ? { direct: next() % 4 ? { clientRequestId: pick(['r', 'q', 'u']) } : {} } : {}) }));
  await directCase('random direct/' + i, list, 's', next() % 8 ? 's' : 'z', pick(['r', 'q', 'w']));
}

// delegationRetry: -1 lost, -2 waiting, else the one fresh record of the source lineage.
let retryRuns = 0;
async function retryCase(label, list, beforeIds, delegationId, sessionId = 's', snapshotSession = 's') {
  const snapshot = { session: snapshotSession === null ? undefined : { id: snapshotSession, delegations: list } };
  const host = { change: async () => snapshot, delegationIds: async () => beforeIds, contract: 1, lost, waiting };
  let expected;
  try {
    const result = await L.delegationRetry({ sessionId, delegationId }, host);
    expected = list.indexOf(result.delegation.item);
  } catch (error) {
    assert.ok(error.tag === 'lost' || error.tag === 'waiting', error.message);
    expected = error.tag === 'lost' ? -1 : -2;
  }
  retryRuns++;
  const view = snapshotSession === sessionId ? list : [];
  const source = view.find(item => item.id === delegationId);
  const origin = source ? source.retryOf ?? source.id : undefined;
  const before = new Set(beforeIds);
  add(label, row('R', flag(source), flag(source?.pendingApproval), csv(view.map(item => flag(before.has(item.id)))),
    csv(view.map(item => flag(source && (item.retryOf ?? item.id) === origin)))), expected, Number);
}
const rec = (id, retryOf, pending) => ({ id, ...(retryOf ? { retryOf } : {}), ...(pending ? { pendingApproval: { id: 'p' } } : {}) });
await retryCase('retry missing source', [rec('b')], ['b'], 'a');
await retryCase('retry empty', [], [], 'a');
await retryCase('retry other session', [rec('a'), rec('n', 'a')], ['a'], 'a', 's', 'z');
await retryCase('retry no session', [], [], 'a', 's', null);
await retryCase('retry waiting', [rec('a', null, true), rec('n', 'a')], ['a'], 'a');
await retryCase('retry one fresh', [rec('a'), rec('n', 'a')], ['a'], 'a');
await retryCase('retry one fresh lineage chain', [rec('a', 'o'), rec('o'), rec('n', 'o')], ['a', 'o'], 'a');
await retryCase('retry none fresh', [rec('a'), rec('b', 'a')], ['a', 'b'], 'a');
await retryCase('retry two fresh', [rec('a'), rec('n', 'a'), rec('m', 'a')], ['a'], 'a');
await retryCase('retry foreign fresh', [rec('a'), rec('n', 'z'), rec('m')], ['a'], 'a');
await retryCase('retry fresh itself is source lineage', [rec('o'), rec('a', 'o'), rec('n')], ['o', 'a'], 'a');
await retryCase('retry duplicate source id', [rec('a'), rec('a', 'x'), rec('n', 'a')], ['a'], 'a');
for (let i = 0; i < Number(count); i++) {
  const ids = ['a', 'b', 'c', 'd', 'e'];
  const list = Array.from({ length: next() % 7 }, (_, k) => rec(next() % 9 ? pick(ids) + (next() % 3 ? k : '') : pick(ids), next() % 2 ? pick([...ids, 'z']) : null, next() % 6 === 0));
  const beforeIds = list.filter(() => next() % 2).map(item => item.id).concat(next() % 4 ? [] : ['ghost']);
  await retryCase('random retry/' + i, list, beforeIds, next() % 8 ? pick(list.length ? list : [rec('a')]).id : 'none', 's', next() % 9 ? 's' : 'z');
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], { input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const lines = run.stdout.trimEnd().split('\n');
  assert.equal(lines.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = lines[i].split('|');
    assert.equal(fields.length, 2);
    try {
      assert.deepStrictEqual(fixture.decode(fields[lane === 'hand' ? 0 : 1]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields.map(f => f.slice(0, 80)), e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
