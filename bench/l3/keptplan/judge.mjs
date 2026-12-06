import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Pinned Lair 33d3e35c src/backend/kept-restore.ts lines 8-116 (type Place, same, class KeptRestore), checked by digest
// plus a few anchor lines, then run for real (types transformed away) with fake store / wire / keptPath.
const sourceLines = readFileSync(joinPath(lair, 'src/backend/kept-restore.ts'), 'utf8').split(/\r?\n/);
const block = sourceLines.slice(7, 116);
assert.equal(createHash('sha256').update(block.join('\n') + '\n').digest('hex'),
  '91fd464dc01a567fa39b36e448cbcc498e72aa354e04a5b6655030779c585acc', 'kept-restore.ts lines 8-116 changed');
assert.equal(sourceLines[9], 'function same(a: KeptState, b?: KeptState): boolean {');
assert.equal(sourceLines[24], '  async plan(): Promise<RestorePlan> {');
assert.equal(sourceLines[95], '  async write(path: string, action: \'write\' | \'trash\', place: Place): Promise<RestoreFileResult> {');
assert.equal(sourceLines[110], '  async trashExpectation(path: string) {');
// strip mode cannot do constructor parameter properties: that one signature (lines 20-21) becomes plain assignments.
const ctor = block.slice(12, 14).join('\n');
assert.ok(ctor.startsWith('  constructor(private readonly store') && ctor.includes('private readonly safeParts'));
const code = block.join('\n').replace(/^export class/m, 'class').replace(ctor,
  '  constructor(store, session, turn, title, safeParts) { this.store = store; this.session = session; this.turn = turn; this.title = title; this.safeParts = safeParts;');
const L = new Function('createHash', 'wire', 'wireKo', 'keptPath',
  stripTypeScriptTypes(code, { mode: 'strip' }) + '\nreturn { KeptRestore, same };')(
  createHash, key => key, key => key, async (_dir, path) => path);

// Host fakes: a path state is { kind, blob?, size? }; probes and reads are recorded to prove the lazy IO order.
const NAMES = { absent: 0, file: 1, skipped: 2, exec: 3, link: 4 };
const kindOf = state => state ? NAMES[state.kind] : 0;
const blobEq = (a, b) => (a?.blob === b?.blob);
const flag = x => x ? 1 : 0;
const row = (...values) => values.join('\t');

const cases = [];
function add(label, input, expected, decode = typeof expected === 'number' ? Number : x => x) { cases.push({ label, input, expected, decode }); }

let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];

const A = { kind: 'file', blob: 'a', size: 1 }, B = { kind: 'file', blob: 'b', size: 2 };
const X = { kind: 'exec', blob: 'a', size: 1 }, XB = { kind: 'exec', blob: 'b', size: 2 };
const K = { kind: 'link', blob: 'a', size: 1 }, KB = { kind: 'link', blob: 'b', size: 2 };
const ABS = { kind: 'absent' };
const SK = { kind: 'skipped', why: 'tooBig' };
const states = [ABS, A, B, X, XB, K, KB, SK];
const afters = [undefined, ABS, A, B, X, K, SK];
const befores = [undefined, ABS, A, B, X, K, SK];

function session(slots, worktreeId) {
  return { id: 's1', projectPath: '/p', worktreeId, turns: slots.map((checkpoint, i) => ({ id: 't' + i, checkpoint })) };
}
function make(slots, probes, readable, safeSecond = true) {
  const log = { probes: 0, reads: 0, places: 0 };
  const store = {
    probe: async () => { log.probes++; return { state: probes[Math.min(log.probes - 1, probes.length - 1)] }; },
    read: async () => { log.reads++; return readable(log.reads) ? Buffer.from('x') : undefined; },
  };
  let calls = 0;
  const safeParts = path => (calls++ < 1 || safeSecond ? path.split('/') : undefined);
  const turn = session(slots, undefined).turns[0];
  const sess = session(slots, undefined);
  return { log, restore: new L.KeptRestore(store, sess, sess.turns[0], 'title', safeParts) };
}
const slotOf = (before, after, flags = {}) => ({ dir: '/p', worktreeId: undefined, ...flags,
  kept: { entries: [{ path: 'f', before, after }] } });

const itemCode = item => {
  if (!item) return 0;
  if (item.group === 'trash') return 200;
  if (item.group === 'restore') return 300;
  assert.equal(item.group, 'protect');
  if (item.note === 'wireWork.restore.keptMissing') return 105;
  if (item.note === 'wireWork.restore.keptReadFailed') return 106;
  const reason = { shared: 1, mixed: 2, unknown: 3, changed: 4 }[item.reason];
  return 100 + { trash: 1, write: 2 }[item.wouldDo] * 10 + reason;
};

// item ladder: one path through plan(); the flags are what the host reads from the facts, the expected value is the real TS
async function itemCase(before, safe, st, readable, after, shared, mixed, label) {
  const slot = slotOf(before, after, { concurrent: shared ? [1] : undefined, mixed });
  const { log, restore } = make([slot], [st], () => readable, safe);
  const plan = await restore.plan();
  assert.equal(plan.ok, true, label);
  assert.ok(plan.items.length <= 1, label);
  const expected = `${log.probes ? 0 : 1},${log.reads},${itemCode(plan.items[0])}`;
  add(label, row('I', flag(before), kindOf(before), flag(safe), kindOf(st), flag(blobEq(st, before)), flag(readable),
    flag(after), kindOf(after), flag(blobEq(st, after)), flag(shared), flag(mixed)), expected);
}
for (const before of befores) for (const st of states) for (const after of afters)
  for (const readable of [true, false]) for (const [shared, mixed] of [[false, false], [true, false], [false, true], [true, true]])
    await itemCase(before, true, st, readable, after, shared, mixed,
      `item ${before?.kind}/${before?.blob} now ${st.kind}/${st.blob} after ${after?.kind}/${after?.blob} r${readable} s${shared} m${mixed}`);
for (const before of befores) for (const st of [ABS, A, SK]) await itemCase(before, false, st, true, A, false, false, `unsafe second ${before?.kind}/${st.kind}`);

// write / trashExpectation: plan first (item made from S0 and before), then probe S1 at the write
async function writeCase(before, s0, s1, action, readOk, placeFail, label) {
  const { log, restore } = make([slotOf(before, s0)], [s0, s1], n => readOk || n < 2);
  const plan = await restore.plan();
  assert.equal(plan.items.length, 1, label);
  log.reads = 1;
  const readAfter = restore;
  let placed = 0;
  const result = await readAfter.write('f', action, async () => { placed++; return placeFail ? { text: 'T', i18n: 'place' } : undefined; });
  const expected = result.outcome === 'pending' ? 1 : result.outcome === 'written' ? 5
    : result.reasonI18n === 'wireWork.restore.keptWriteChanged' ? 0 : result.reasonI18n === 'wireWork.restore.keptWriteMissing' ? 2
    : result.reasonI18n === 'wireWork.restore.keptReadFailed' ? 3 : 4;
  assert.equal(placed > 0, expected >= 4, label);
  const planned = s0;
  add(label, row('W', 1, kindOf(s1), kindOf(planned), flag(blobEq(s1, planned)), action === 'trash' ? 1 : 2, kindOf(before), flag(readOk), flag(placeFail)), expected);
}
async function missingItemCase(label, probe, action) {
  const { restore } = make([slotOf(A, B)], [probe], () => true);
  // no plan(): the work map is empty, so the write is skipped as changed
  const result = await restore.write('f', action, async () => assert.fail('place'));
  assert.equal(result.reasonI18n, 'wireWork.restore.keptWriteChanged');
  add(label, row('W', 0, kindOf(probe), 0, 0, action === 'trash' ? 1 : 2, 1, 1, 0), 0);
}
for (const before of [ABS, A, X, K]) for (const s0 of states) {
  if (s0.kind === 'skipped' || L.same(s0, before)) continue;
  for (const s1 of states) for (const action of ['write', 'trash']) for (const readOk of [true, false]) for (const placeFail of [false, true])
    await writeCase(before, s0, s1, action, readOk, placeFail, `write ${before.kind} planned ${s0.kind}/${s0.blob} now ${s1.kind}/${s1.blob} ${action} r${readOk} p${placeFail}`);
  // trashExpectation
  for (const s1 of states) {
    const { restore } = make([slotOf(before, s0)], [s0, s1], () => true);
    await restore.plan();
    const got = await restore.trashExpectation('f');
    add(`trash expect ${before.kind} planned ${s0.kind}/${s0.blob} now ${s1.kind}/${s1.blob}`,
      row('E', kindOf(s1), 1, kindOf(s0), flag(blobEq(s1, s0))), flag(got !== undefined));
    if (got) assert.deepEqual(got, { kind: s1.kind, size: s1.size, sha256: s1.blob });
  }
}
for (const s1 of states) {
  const { restore } = make([slotOf(A, B)], [s1], () => true);
  const got = await restore.trashExpectation('f');
  assert.equal(got, undefined);
  add(`trash expect no item now ${s1.kind}`, row('E', kindOf(s1), 0, 0, 0), 0);
}
for (const s1 of [ABS, A, B, SK]) for (const action of ['write', 'trash']) await missingItemCase(`write no item ${s1.kind} ${action}`, s1, action);

// same()
for (const a of states) for (const b of [undefined, ...states])
  add(`same ${a.kind}/${a.blob} ${b?.kind}/${b?.blob}`, row('S', kindOf(a), flag(b), kindOf(b), flag(blobEq(a, b))), flag(L.same(a, b)));

// turn gate: the folder / snapshot refusals and the shared / mixed flags, observed through plan()
const gateCode = plan => plan.ok ? undefined : plan.reasonI18n === 'wireWork.restore.turnMovedFolder' ? -1 : -2;
async function turnCase(slotsSpec, label) {
  const slots = slotsSpec.map(s => s && ({
    dir: s.moved ? '/other' : '/p', worktreeId: undefined,
    ...(s.snapshot ? { before: {} } : {}),
    ...(s.concurrent ? { concurrent: [1] } : {}), ...(s.overflow ? { concurrentOverflow: true } : {}), ...(s.mixed ? { mixed: true } : {}),
    kept: { entries: [{ path: 'f', before: ABS, after: A }] },
  }));
  const { restore } = make(slots, [A], () => true);
  const plan = await restore.plan();
  let expected;
  if (!plan.ok) expected = gateCode(plan);
  else {
    const item = plan.items[0];
    // before ABS, state A: trash; reason shared > mixed > none (after equals the state)
    expected = item?.reason === 'shared' ? 1 : item?.reason === 'mixed' ? 2 : 0;
  }
  const text = slotsSpec.map(s => s ? [1, flag(s.moved), flag(s.snapshot), flag(s.concurrent), flag(s.overflow), flag(s.mixed)].join(',') : '0,0,0,0,0,0').join(';');
  add(label, row('T', text), expected, Number);
}
const turnFlags = ['moved', 'snapshot', 'concurrent', 'overflow', 'mixed'];
for (let mask = 0; mask < 32; mask++) {
  const one = Object.fromEntries(turnFlags.map((name, i) => [name, !!(mask & (1 << i))]));
  await turnCase([one], 'turn single ' + mask);
}
for (let i = 0; i < Number(count) + 200; i++) {
  const slots = Array.from({ length: 1 + next() % 3 }, () => next() % 6 === 0 ? undefined
    : Object.fromEntries(turnFlags.map(name => [name, next() % (name === 'moved' || name === 'snapshot' ? 9 : 3) === 0])));
  await turnCase(slots, 'turn random ' + i);
}
for (let i = 0; i < Number(count) * 3; i++) {
  const before = pick(befores), st = pick(states), after = pick(afters);
  await itemCase(before, next() % 12 !== 0, st, next() % 4 !== 0, after, next() % 5 === 0, next() % 5 === 0, 'item random ' + i);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair source');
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
