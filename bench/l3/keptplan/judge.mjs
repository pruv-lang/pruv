import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// The judged block is lines 8-116 of the pinned src/backend/kept-restore.ts; run.py asserts them by number and sha256
// before this file reads them. The block runs for real (types stripped) with a fake store / wire / keptPath.
const sourceLines = readFileSync(joinPath(lair, 'src/backend/kept-restore.ts'), 'utf8').split(/\r?\n/);
const block = sourceLines.slice(7, 116);
// strip mode cannot do constructor parameter properties: that one signature (block lines 13-14) becomes assignments.
const signature = block.slice(12, 14).join('\n');
const names = [...signature.matchAll(/\breadonly\s+(\w+)\s*:/g)].map(m => m[1]);
assert.equal(names.length, 5, 'constructor parameter list moved');
const plain = signature.slice(0, signature.indexOf('(')) + `(${names.join(', ')}) { ` + names.map(n => `this.${n} = ${n};`).join(' ');
const code = block.join('\n').replace(/^export class/m, 'class').replace(signature, () => plain);
const L = new Function('createHash', 'wire', 'wireKo', 'keptPath',
  stripTypeScriptTypes(code, { mode: 'strip' }) + '\nreturn { KeptRestore, same };')(
  createHash, key => key, key => key, async (_dir, path) => path);

// Host fakes: a path state is { kind, blob?, size? }; probes and reads are recorded to prove the lazy IO order.
const NAMES = { absent: 'Absent', file: 'File', skipped: 'Skipped', exec: 'Exec', link: 'Link' };
const kindOf = state => state ? NAMES[state.kind] : '~';
const blobEq = (a, b) => (a?.blob === b?.blob);
const flag = x => x ? 1 : 0;
const row = (...values) => values.join('\t');

const cases = [];
const counts = { table: 0, boundary: 0, random: 0 };
let group = 'table';
function add(label, input, expected) { counts[group]++; cases.push({ label, input, expected: String(expected) }); }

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
  const sess = session(slots, undefined);
  return { log, restore: new L.KeptRestore(store, sess, sess.turns[0] ?? { id: 'alone' }, 'title', safeParts) };
}
const slotOf = (before, after, flags = {}) => ({ dir: '/p', worktreeId: undefined, ...flags,
  kept: { entries: [{ path: 'f', before, after }] } });

const verdictName = item => {
  if (!item) return 'Nothing';
  if (item.group === 'trash') return 'Trash';
  if (item.group === 'restore') return 'Restore';
  assert.equal(item.group, 'protect');
  if (item.note === 'wireWork.restore.keptMissing') return 'Missing';
  if (item.note === 'wireWork.restore.keptReadFailed') return 'ReadFailed';
  const reason = { shared: 'Shared', mixed: 'Mixed', unknown: 'Unknown', changed: 'Changed' }[item.reason];
  return `Protect(${{ trash: 'Trash', write: 'Write' }[item.wouldDo]} ${reason})`;
};

// item ladder: one path through plan(); the flags are what the host reads from the facts, the expected value is the real TS
async function itemCase(before, safe, st, readable, after, shared, mixed, label) {
  const slot = slotOf(before, after, { concurrent: shared ? [1] : undefined, mixed });
  const { log, restore } = make([slot], [st], () => readable, safe);
  const plan = await restore.plan();
  assert.equal(plan.ok, true, label);
  assert.ok(plan.items.length <= 1, label);
  const expected = `${log.probes ? 'Probe' : 'ProtectMissing'},${log.reads},${verdictName(plan.items[0])}`;
  add(label, row('I', kindOf(before), flag(safe), kindOf(st), flag(blobEq(st, before)), flag(readable),
    kindOf(after), flag(blobEq(st, after)), flag(shared), flag(mixed)), expected);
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
  const expected = result.outcome === 'pending' ? 'Pending' : result.outcome === 'written' ? 'Written'
    : result.reasonI18n === 'wireWork.restore.keptWriteChanged' ? 'Changed' : result.reasonI18n === 'wireWork.restore.keptWriteMissing' ? 'Missing'
    : result.reasonI18n === 'wireWork.restore.keptReadFailed' ? 'ReadFailed' : 'PlaceFailed';
  assert.equal(placed > 0, expected === 'Written' || expected === 'PlaceFailed', label);
  const asked = action === 'trash' ? 'Trash' : 'Write';
  add(label, row('W', `${asked}:${kindOf(before)}`, kindOf(s1), kindOf(s0), flag(blobEq(s1, s0)), flag(readOk), flag(placeFail)), expected);
}
async function missingItemCase(label, probe, action) {
  const { restore } = make([slotOf(A, B)], [probe], () => true);
  // no plan(): the work map is empty, so the write is skipped as changed
  const result = await restore.write('f', action, async () => assert.fail('place'));
  assert.equal(result.reasonI18n, 'wireWork.restore.keptWriteChanged');
  add(label, row('W', '~', kindOf(probe), kindOf(probe), 1, 1, 0), 'Changed');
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
  add(`trash expect no item now ${s1.kind}`, row('E', kindOf(s1), 0, kindOf(s1), 1), 0);
}
for (const s1 of [ABS, A, B, SK]) for (const action of ['write', 'trash']) await missingItemCase(`write no item ${s1.kind} ${action}`, s1, action);

// same()
for (const a of states) for (const b of [undefined, ...states])
  add(`same ${a.kind}/${a.blob} ${b?.kind}/${b?.blob}`, row('S', kindOf(a), kindOf(b), flag(blobEq(a, b))), flag(L.same(a, b)));

// turn gate: the folder / snapshot refusals and the shared / mixed flags, observed through plan()
const refusalName = plan => plan.reasonI18n === 'wireWork.restore.turnMovedFolder' ? 'OtherFolder' : 'Snapshots';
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
  if (!plan.ok) expected = refusalName(plan);
  else {
    const item = plan.items[0];
    // before ABS, state A: trash; reason shared > mixed > none (after equals the state)
    expected = item?.reason === 'shared' ? 'Shared' : item?.reason === 'mixed' ? 'Mixed' : 'Clean';
  }
  const text = slotsSpec.map(s => s ? [s.moved, s.snapshot, s.concurrent, s.overflow, s.mixed].map(flag).join(',') : '~').join(';');
  add(label, row('T', text || '_'), expected);
}
const turnFlags = ['moved', 'snapshot', 'concurrent', 'overflow', 'mixed'];
for (let mask = 0; mask < 32; mask++) {
  const one = Object.fromEntries(turnFlags.map((name, i) => [name, !!(mask & (1 << i))]));
  await turnCase([one], 'turn single ' + mask);
}
group = 'random';
for (let i = 0; i < Number(count) + 200; i++) {
  const slots = Array.from({ length: 1 + next() % 3 }, () => next() % 6 === 0 ? undefined
    : Object.fromEntries(turnFlags.map(name => [name, next() % (name === 'moved' || name === 'snapshot' ? 9 : 3) === 0])));
  await turnCase(slots, 'turn random ' + i);
}
for (let i = 0; i < Number(count) * 3; i++) {
  const before = pick(befores), st = pick(states), after = pick(afters);
  await itemCase(before, next() % 12 !== 0, st, next() % 4 !== 0, after, next() % 5 === 0, next() % 5 === 0, 'item random ' + i);
}

// boundaries the generators above rarely or never make
group = 'boundary';
// same() over every kind pair, the undefined and the absent right side, with equal and unequal blobs
for (const a of ['absent', 'file', 'skipped', 'exec', 'link']) for (const b of [undefined, 'absent', 'file', 'skipped', 'exec', 'link'])
  for (const equal of [true, false]) {
    const left = { kind: a, blob: 'a' }, right = b && { kind: b, blob: equal ? 'a' : 'b' };
    add(`same boundary ${a} ${b} ${equal}`, row('S', kindOf(left), kindOf(right), flag(equal)), flag(L.same(left, right)));
  }
await turnCase([], 'turn no slot at all');
await turnCase([undefined], 'turn one turn without a checkpoint');
await turnCase([{ moved: true, snapshot: true }], 'turn moved and snapshot');
await turnCase([{ concurrent: true }, undefined, { mixed: true }], 'turn flags kept across an empty slot');
for (const before of [undefined, ABS, SK]) await itemCase(before, false, A, true, A, false, false, `unsafe before ${before?.kind}`);
// every verdict once, every action x reason pair
await itemCase(A, true, A, true, A, false, false, 'verdict nothing');
await itemCase(A, true, B, false, B, false, false, 'verdict missing');
await itemCase(A, true, SK, true, A, false, false, 'verdict read failed');
await itemCase(ABS, true, A, true, A, false, false, 'verdict trash');
await itemCase(A, true, B, true, B, false, false, 'verdict restore');
for (const [before, now] of [[ABS, A], [A, B]]) for (const [after, shared, mixed] of
  [[now, true, false], [now, false, true], [undefined, false, false], [X, false, false]])
  await itemCase(before, true, now, true, after, shared, mixed, `verdict protect ${before.kind} ${after?.kind} s${shared} m${mixed}`);
for (const action of ['write', 'trash']) await missingItemCase(`write unplanned ${action}`, A, action);
for (const readOk of [true, false]) for (const placeFail of [false, true])
  await writeCase(A, B, B, 'write', readOk, placeFail, `write end r${readOk} p${placeFail}`);
// a queued item whose before state holds no blob: plan() never queues a skipped one, so the work map is filled by hand
for (const before of [ABS, SK]) for (const action of ['write', 'trash']) {
  const { restore } = make([slotOf(A, B)], [B], () => true);
  restore.work.set('f', { current: B, before });
  const result = await restore.write('f', action, async () => assert.fail('place'));
  const expected = result.outcome === 'pending' ? 'Pending' : 'Missing';
  if (expected === 'Missing') assert.equal(result.reasonI18n, 'wireWork.restore.keptWriteMissing');
  const asked = action === 'trash' ? 'Trash' : 'Write';
  add(`write item without a blob ${before.kind} ${action}`, row('W', `${asked}:${kindOf(before)}`, kindOf(B), kindOf(B), 1, 1, 0), expected);
}

if (!runner) {
  console.log(`${cases.length} fixtures generated from pinned Lair source (${counts.table} table, ${counts.boundary} boundary, ${counts.random} random)`);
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
      assert.strictEqual(fields[lane === 'hand' ? 0 : 1], fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields.map(f => f.slice(0, 80)), e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
