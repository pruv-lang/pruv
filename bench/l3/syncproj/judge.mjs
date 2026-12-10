import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [dir, seed = '1', count = '600'] = process.argv.slice(2);
const hash = text => createHash('sha256').update(text).digest('hex');
function pinned(path, digest) {
  const bytes = readFileSync(join(dir, path));
  assert.equal(hash(bytes), digest, path);
  return bytes.toString('utf8').split('\n');
}

const engine = pinned('src/backend/sync-engine.ts',
  'd492023a4d819ea62f1e04109220723a8d3add54284e3f753094cd479b180a4a');
const contract = pinned('src/shared/sync-contract.ts',
  'd39121c896fb24a58201dd539d59d46ba53e4e99f8928081ef1c9b0eca3dee84');
function extract(lines, first, last, opening, closing) {
  assert.ok(lines[first - 1].startsWith(opening), 'opening line ' + first);
  assert.ok(lines[last - 1].endsWith(closing), 'closing line ' + last);
  return lines.slice(first - 1, last).join('\n').replace(/^export /gm, '');
}
const engineParts = [
  [22, 22, 'const TERMINAL = ', ');'],
  [23, 23, 'const SAFE_ID = ', '$/i;'],
  [44, 44, 'export function vvLeq(', '; }'],
  [45, 49, 'export function vvMerge(', '}'],
  [50, 50, 'const vvEqual = ', ';'],
  [51, 53, 'function vvValid(', '}'],
  [56, 62, 'export function conflictCopyId(', '}'],
  [73, 78, 'function refOf(', '}'],
  [81, 86, 'function shareCompaction(', '}'],
  [89, 92, 'function shareBranch(', '}'],
  [95, 122, 'export function projectSession(', '}'],
  [142, 145, 'const safeFileName = ', '};'],
  [752, 763, 'function needsCopy(', '}'],
];
assert.equal(engine[763], '');
const names = [
  'SYNC_SESSION_FIELDS', 'SYNC_TURN_FIELDS', 'TERMINAL', 'SAFE_ID', 'vvLeq', 'vvMerge',
  'vvEqual', 'vvValid', 'conflictCopyId', 'refOf', 'shareCompaction', 'shareBranch',
  'projectSession', 'safeFileName', 'needsCopy',
];
const snippets = [
  extract(contract, 31, 31, 'export const SYNC_SESSION_FIELDS = ', 'as const;'),
  extract(contract, 33, 34, 'export const SYNC_TURN_FIELDS = ', 'as const;'),
  ...engineParts.map(args => extract(engine, ...args)),
];
const load = new Function('sha256', 'validDeviceId', 'clean',
  stripTypeScriptTypes(snippets.join('\n')) + '\nreturn {' + names.join(',') + '};');
let shaInput;
const api = load(text => {
  shaInput = text;
  return hash(text);
}, name => name.startsWith('ok:'), value => JSON.parse(JSON.stringify(value ?? null)));

const cases = [];
const utf8 = value => {
  assert.ok(value.isWellFormed(), 'a JS input must have a UTF-8 representation');
  return Buffer.from(value).toString('hex') || '-';
};
const encoded = value => value === null ? 'x' : typeof value === 'string' ? utf8(value) :
  typeof value === 'bigint' ? value.toString() : String(Number(value));
// A list is its length followed by the items; a record item is its fields in order.
const list = items => [{ count: items.length }, ...items];
const text = value => ({ text: value });
const add = (operation, args, expected) => {
  cases.push({ input: [operation, ...args.flat(Infinity).map(value => typeof value === 'object' && value?.count !== undefined
    ? String(value.count) : encoded(value))].join(' '),
  expected: typeof expected === 'string' ? expected :
    typeof expected === 'boolean' ? String(Number(expected)) : 'S' + utf8(expected.text) });
};
const owns = (object, key) => Object.hasOwn(object, key);
const ctx = { deviceId: 'mine', deviceName: 'current' };
const project = (session = {}, turns = [], context = ctx) =>
  api.projectSession({ ...session, turns }, context);

function status(value) {
  const expected = api.TERMINAL.has(value);
  assert.equal(project({}, [{ status: value }]).turns.length, Number(expected));
  add('terminal', [value], expected);
}
function sessionField(key) {
  const marker = { startOp: 'local', compare: 'local', portable: true };
  const input = Object.fromEntries([[key, key === 'compactions' ? [marker] : marker]]);
  const actual = project(input).session;
  let expected = 0;
  if (owns(actual, key)) {
    if (key === 'sync') {
      // A falsy own value is replaced with the stamp, even when explicitly present.
      assert.equal(project({ sync: null }).session.sync.owner, ctx.deviceId);
      expected = 4;
    } else if (Array.isArray(actual[key])) {
      assert.deepEqual(actual[key], [api.shareCompaction(marker)]);
      assert.deepEqual(project({ compactions: marker }).session.compactions, marker);
      expected = 2;
    } else if (!owns(actual[key], 'startOp')) {
      assert.deepEqual(actual[key], api.shareBranch(marker));
      assert.equal(project({ branch: false }).session.branch, false);
      expected = 3;
    } else {
      assert.deepEqual(actual[key], marker);
      expected = 1;
    }
  }
  add('session', [key], ['Drop', 'Copy', 'Compactions', 'Branch', 'SyncStamp'][expected]);
}
function turnField(key, input) {
  const actual = project({}, [{ status: 'completed', ...Object.fromEntries([[key, input]]) }]).turns[0];
  const expected = !actual || !owns(actual, key) ? 0 :
    key === 'attachments' ? 2 : key === 'execution' ? 3 : 1;
  if (expected === 1) assert.deepEqual(actual[key], input);
  if (expected === 2) assert.deepEqual(actual[key], (input ?? []).map(api.refOf));
  if (expected === 3) assert.deepEqual(actual[key], { engine: input.engine, model: input.model });
  add('turn', [key, input !== undefined, !!input], ['Omit', 'Copy', 'AttachmentRefs', 'Execution'][expected]);
}
function reference(mode, sha256, originPath) {
  const input = { id: 'id', name: 'name', size: 8, mode, sha256, originPath, path: 'fallback' };
  const actual = api.refOf(input);
  assert.deepEqual(project({}, [{ status: 'completed', attachments: [input] }]).turns[0].attachments, [actual]);
  assert.deepEqual([actual.id, actual.name, actual.size, actual.kind], ['id', 'name', 8, mode]);
  if (owns(actual, 'sha256')) assert.equal(actual.sha256, sha256);
  if (owns(actual, 'originPath')) assert.equal(actual.originPath, originPath ?? input.path);
  const fallback = owns(actual, 'originPath') && actual.originPath === input.path;
  add('ref', [mode, !!sha256, originPath != null],
    [owns(actual, 'sha256'), owns(actual, 'originPath') && !fallback, fallback].map(Number).join(''));
}
function stamp(own, mine, conflict, path, name) {
  const original = own ? {
    owner: mine ? ctx.deviceId : 'other', ownerName: 'old', originProjectPath: 'old-path',
    originProjectName: 'old-name', ...(conflict ? { conflictOf: 'original' } : {}),
  } : undefined;
  const { sync } = project({ sync: original, projectPath: path }, [], { ...ctx, projectName: name }).session;
  let bits = 0;
  if (!original && sync.owner === ctx.deviceId) bits |= 1;
  if (sync.ownerName === ctx.deviceName) {
    bits |= 2;
    bits |= !owns(sync, 'originProjectPath') ? 8 : sync.originProjectPath === path ? 4 : 0;
    bits |= !owns(sync, 'originProjectName') ? 32 : sync.originProjectName === name ? 16 : 0;
  } else {
    assert.deepEqual(sync, original);
  }
  assert.equal(sync.conflictOf, original?.conflictOf);
  add('stamp', [own, mine, conflict, !!path, !!name], [1, 2, 4, 8, 16, 32].map(b => bits & b ? 1 : 0).join(''));
}

let cuts = 0;
function file(name) {
  let expected = api.safeFileName(name);
  if (!expected.isWellFormed()) {
    // KD-1 applies only to a trailing high surrogate at the JS slice boundary.
    assert.equal(expected.length, 150);
    assert.match(expected, /[\uD800-\uDBFF]$/u);
    expected = expected.slice(0, -1);
    assert.ok(expected.isWellFormed());
    cuts++;
  }
  add('file', [name], text(expected));
}
function conflict(id, loser) {
  const expected = api.conflictCopyId(id, loser);
  assert.equal(shaInput, id + '|' + loser);
  add('conflict', [hash(shaInput)], text(expected));
}
let orders = 0;
function vectors(a, b) {
  const ao = Object.fromEntries(a), bo = Object.fromEntries(b);
  const ak = a.map(([key]) => key), an = a.map(([, value]) => value);
  const bk = b.map(([key]) => key), bn = b.map(([, value]) => value);
  const args = [list(a.map(([key, n]) => [key, n])), list(b.map(([key, n]) => [key, n]))];
  add('leq', args, api.vvLeq(ao, bo));
  add('equal', args, api.vvEqual(ao, bo));
  const merged = api.vvMerge(ao, bo);
  const incoming = [...new Set([...ak, ...bk])];
  const outgoing = Object.keys(merged);
  assert.deepEqual([...outgoing].sort(), [...incoming].sort());
  if (outgoing.some((key, i) => key !== incoming[i])) {
    // KD-3 applies to JS array index keys only. The host retains input order.
    const ordinary = key => !(/^(0|[1-9][0-9]*)$/.test(key) && Number(key) < 2 ** 32 - 1);
    assert.deepEqual(outgoing.filter(ordinary), incoming.filter(ordinary));
    assert.deepEqual(outgoing.filter(k => !ordinary(k)), incoming.filter(k => !ordinary(k)).sort((x, y) => x - y));
    orders++;
  }
  const sources = incoming.map(key => {
    const i = ak.indexOf(key), j = bk.indexOf(key);
    if (i >= 0 && an[i] === merged[key]) return 'A' + i;
    assert.ok(j >= 0 && bn[j] === merged[key]);
    return 'B' + j;
  });
  add('merge', args, sources.join(','));
}
function valid(value) {
  const object = !!value && typeof value === 'object' && !Array.isArray(value);
  const entries = object ? Object.entries(value) : [];
  // VvCheck.n is None for anything but a safe non-negative integer.
  add('valid', [object, list(entries.map(([key, n]) =>
    [key.startsWith('ok:'), Number.isSafeInteger(n) && n >= 0 ? BigInt(n) : null]))], api.vvValid(value));
}
function copy(loser, winner, tomb) {
  const texts = turns => list(turns.map(t => {
    assert.equal(typeof t.prompt, 'string');
    assert.equal(typeof t.reply, 'string');
    return [String(t.id), t.prompt, t.reply];
  }));
  const actual = api.needsCopy({ turns: loser }, winner && { turns: winner }, tomb);
  const at = [null, 'diverged', 'deleted-elsewhere'].indexOf(actual);
  assert.ok(at >= 0);
  add('copy', [texts(loser), !!winner, texts(winner ?? []), list(tomb ?? [])], ['Same', 'Diverged', 'DeletedElsewhere'][at]);
}
const turn = (id, prompt = '질문', reply = '😀') => ({ id, prompt, reply });

for (const value of ['completed', 'failed', 'interrupted', 'unknown', 'running', '', 'Completed', 'completed\n']) status(value);
const uuid = '01234567-89aB-CdEf-0123-456789AbCdEf';
for (const value of [uuid, '', uuid + '\n', uuid + '\0', uuid.slice(1), uuid.replace('C', 'Ｇ'),
  ...Array.from(uuid, (_, i) => uuid.slice(0, i) + (uuid[i] === '-' ? 'f' : 'g') + uuid.slice(i + 1))]) {
  add('safe_id', [value], api.SAFE_ID.test(value));
}
for (const key of [...api.SYNC_SESSION_FIELDS, 'projectPath', 'projectId', 'turns', 'instructionlanguage', '', 'title\0']) sessionField(key);
for (const key of [...api.SYNC_TURN_FIELDS, 'private', '', 'execution\0']) {
  if (key === 'status') {
    turnField(key, 'completed');
    continue;
  }
  const values = key === 'attachments' ? [undefined, null, [], [{ id: 'a', name: 'n', size: 1, mode: 'copy' }]] :
    key === 'execution' ? [undefined, null, false, 0, '', { engine: 'e', model: 'm', account: 'local' }] :
      key === 'autoCompactions' ? [undefined, null, [], [{ at: 1 }]] :
      [undefined, null, false, 0, '', 'value'];
  for (const value of values) turnField(key, value);
}
function keep(item) {
  const projected = project({ compactions: [item] }).session.compactions;
  add('keep', [!!item, item?.status === 'running'], projected.length !== 0);
  if (projected.length) assert.deepEqual(projected[0], api.shareCompaction(item));
}
function compaction(key, value) {
  const shared = api.shareCompaction(Object.fromEntries([[key, value]]));
  const expected = !owns(shared, key) ? 1 : Array.isArray(shared[key]?.documents) &&
    shared[key].documents.length === 0 ? 2 : 0;
  if (expected === 2) {
    assert.deepEqual(shared[key], { ...value, documents: [] });
  } else if (expected === 0) {
    assert.deepEqual(shared[key], value);
  }
  // The host decides whether to apply the restart action for a specific value.
  if (key !== 'restart' || (value && typeof value === 'object')) add('compaction', [key], ['Keep', 'DropField', 'ResetDocuments'][expected]);
  else assert.equal(expected, 0);
}
function branch(key, value) {
  const input = Object.fromEntries([[key, value]]);
  const shared = api.shareBranch(input);
  assert.deepEqual(project({ branch: input }).session.branch, shared);
  add('branch', [key], owns(shared, key));
}
for (const item of [null, undefined, false, 0, '', {}, { status: 'running' },
  { status: 'failed' }, { status: 'Running' }, { status: 0 }]) keep(item);
for (const key of ['account', 'threadId', 'restart', 'status', 'documents', 'compare', '', '__proto__']) {
  for (const value of [{ documents: ['local'], retained: true }, false, null, 'value', []]) compaction(key, value);
}
for (const key of ['startOp', 'compare', 'id', 'restart', '', '__proto__']) branch(key, 7);
for (const mode of ['copy', 'reference', 'unknown', '']) {
  for (const sha of [undefined, null, '', 'digest']) {
    for (const origin of [undefined, null, '', 'original']) reference(mode, sha, origin);
  }
}
for (let bits = 0; bits < 32; bits++) {
  stamp(!!(bits & 1), !!(bits & 2), !!(bits & 4), bits & 8 ? '/new' : '', bits & 16 ? 'new' : undefined);
}

const max = Number.MAX_SAFE_INTEGER;
for (const value of [null, undefined, [], 0, true, '', {}, {'ok:a': 0}, {'ok:a': -0},
  {'bad:a': 1}, {'ok:a': max}, {'ok:a': max + 1}, {'ok:a': max + 2},
  {'ok:a': -1}, {'ok:a': 0.5}, {'ok:a': NaN}, {'ok:a': Infinity}, {'ok:a': null},
  {'ok:a': '9'}, {'ok:a': true}, {'ok:a': {}}, {'ok:a': 2 ** 63}, {'ok:a': -(2 ** 63)}]) valid(value);
vectors([], []);
vectors([['zero', 0]], []);
vectors([['nonzero', 1]], []);
vectors([], [['new', 0]]);
vectors([['one', max], ['two', 1]], [['two', max], ['one', max], ['three', 0]]);
vectors([['z', 5], ['10', 2], ['1', 0], ['4294967295', 5]], [['4', 1], ['z', 2], ['01', 1]]);
// KD-2: explicit probes of inherited lookups, outside the host vector contract.
for (const key of ['toString', '__proto__']) {
  const left = Object.fromEntries([[key, 0]]);
  assert.equal(api.vvLeq(left, {}), false);
  assert.equal(api.vvLeq(left, Object.create(null)), true);
}
assert.ok(Number.isNaN(api.vvMerge({}, { toString: 2 }).toString));
assert.equal(owns(api.vvMerge({}, Object.fromEntries([['__proto__', 2]])), '__proto__'), false);

const white = ['\t', '\n', '\v', '\f', '\r', ' ', '\u00a0', '\u1680',
  ...Array.from({ length: 11 }, (_, i) => String.fromCharCode(0x2000 + i)),
  '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff'];
const forbidden = '\\/:*?"<>|' + Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)).join('') + '\x7f';
for (const s of ['', '.', '..', '...', 'a', ' . ', '\u0085', '\u180e', '\u200b', forbidden,
  'a'.repeat(149) + ' z', 'a'.repeat(150) + '😀', 'a'.repeat(149) + '😀',
  'a'.repeat(148) + '😀z', '한'.repeat(149) + '😀z', '😀'.repeat(76),
  '\ufeff' + '한'.repeat(150) + '\u3000']) file(s);
for (const s of [...white, '\u0085', '\u180e']) {
  file(s);
  file(s + '.' + s);
  file(s + 'a' + s);
}
// KD-4: Node accepts lone surrogates. Sending them through UTF-8 would change the input.
for (const s of ['\ud800', '\udfff']) assert.equal(api.safeFileName(s), s);
conflict('', '');
conflict('해😀', 'x');
for (let i = 0; i < 32; i++) conflict('id', String(i));

copy([], undefined, undefined);
copy([turn('t')], undefined, undefined);
copy([turn('t'), turn('t')], undefined, ['t', 't']);
copy([turn('missing')], [], ['missing']);
copy([turn('t')], [turn('t', 'different'), turn('t')], []);
copy([turn('t')], [turn('t'), turn('t', 'different')], []);
copy([turn('t')], [turn('t', '질문', 'different')], []);
copy([turn(0)], [turn('0')], []);

// Port-only guards with no TypeScript analogue: a short or non-hex digest, and a number the host should have mapped to None.
add('conflict', ['f'.repeat(31)], text(''));
add('conflict', ['f'.repeat(31) + 'g' + 'f'.repeat(32)], text(''));
add('valid', [true, list([[true, 9007199254740992n]])], false);
add('valid', [true, list([[true, 18446744073709551615n]])], false);

// Fixed boundary cases (GAPS LMAPWXWY-T1): every text input with each special text, every list empty, bools all false / true.
const fixedStart = cases.length;
const special = [...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\ufeff',
  'a'.repeat(150), 'a'.repeat(151), 'a'.repeat(4096), '\ud83d\ude00'.repeat(1024)];
for (const s of special) {
  for (const value of [s, 'completed' + s]) status(value);
  for (const value of [s, uuid + s, s + uuid.slice(s.length)]) add('safe_id', [value], api.SAFE_ID.test(value));
  conflict(s, 'x');
  conflict('x', s);
  for (const value of [s, 'a' + s + 'b', s + 'a' + s]) file(value);
  for (const value of [s, 'title' + s]) sessionField(value);
  for (const value of [s, 'prompt' + s]) turnField(value, 'value');
  for (const value of [s, 'account' + s]) compaction(value, 'value');
  for (const value of [s, 'startOp' + s]) branch(value, 7);
  for (const value of [s, 'copy' + s, 'reference' + s]) reference(value, 'sha', 'origin');
  vectors([[s, 1]], [[s, 1]]);
  vectors([['k' + s, 2]], [['k', 1]]);
  vectors([['k', 1]], [[s, 2], ['k', 1]]);
  valid({ ['ok:' + s]: 1 });
  valid({ ['bad' + s]: 1 });
  copy([turn(s, s, s)], [turn(s, s, s)], []);
  copy([turn(s, s, s)], [turn(s, s + 'x', s)], []);
  copy([turn(s, s, s)], [turn(s, s, s + 'x')], []);
  copy([turn(s)], undefined, [s]);
  copy([turn(s)], undefined, [s + 'x']);
}
status('');
add('safe_id', [''], false);
file('');
sessionField('');
turnField('', undefined);
reference('', undefined, undefined);
keep(null);
keep({ status: 'running' });
for (const all of [false, true]) stamp(all, all, all, all ? '/p' : '', all ? 'n' : undefined);
for (const value of [null, {}, []]) valid(value);
vectors([], []);
vectors([['a', 1]], []);
vectors([], [['a', 1]]);
for (const losers of [[], [turn('t')]]) {
  for (const winner of [undefined, [], [turn('t')]]) {
    for (const tomb of [undefined, [], ['t']]) copy(losers, winner, tomb);
  }
}
const fixed = cases.length - fixedStart;

let state = Number(seed) >>> 0;
const rand = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const pick = array => array[rand(array.length)];
const alphabet = [...white, ...forbidden, 'a', '한', '😀', '.', '\u0085'];
for (let i = 0; i < Number(count); i++) {
  switch (i % 14) {
    case 0: {
      const length = rand(220);
      file(Array.from({ length }, () => pick(alphabet)).join(''));
      break;
    }
    case 1: {
      const keyPool = ['a', 'b', 'c', 'd', '한', '😀', 'z', '10', '0', '01'];
      const entries = () => [...new Map(Array.from({ length: rand(14) },
        () => [pick(keyPool), pick([0, 1, 2, max - 1, max])]))];
      vectors(entries(), entries());
      break;
    }
    case 2: {
      const turns = () => Array.from({ length: rand(12) }, () =>
        turn(String(rand(6)), pick(['질문', 'x', '']), pick(['😀', 'y', ''])));
      const winner = turns();
      const loser = rand(2) ? turns() : winner.slice(rand(winner.length + 1));
      copy(loser, rand(2) ? winner : undefined, winner.map(t => t.id));
      break;
    }
    case 3: conflict('id:' + rand(0x10000), 'loser:' + rand(0x10000)); break;
    case 4: valid(Object.fromEntries(Array.from({ length: rand(6) }, (_, j) =>
      [pick(['ok:', 'bad:']) + j, pick([0, -1, max, max + 1, 1.5, true])]))); break;
    case 5: {
      const id = Array.from(uuid, c => c === '-' ? c : pick('0123456789abcdefABCDEF')).join('');
      const at = rand(36);
      const value = rand(2) ? id : id.slice(0, at) + pick(['g', '-', 'é']) + id.slice(at + 1);
      add('safe_id', [value], api.SAFE_ID.test(value));
      break;
    }
    case 6: sessionField(pick([...api.SYNC_SESSION_FIELDS, 'local' + rand(4)])); break;
    case 7: turnField(pick(api.SYNC_TURN_FIELDS.filter(k => !['status', 'attachments', 'execution'].includes(k))),
      pick([undefined, null, 'text', true, 5])); break;
    case 8: status(pick([...api.TERMINAL, 'local' + rand(4)])); break;
    case 9: reference(pick(['copy', 'reference', 'local']), pick(['', 'sha', null]), pick(['', 'origin', null])); break;
    case 10: keep(pick([false, null, { status: pick(['running', 'failed', 'completed', 'running ']) }])); break;
    case 11: compaction(pick(['account', 'threadId', 'restart', 'local' + rand(8)]),
      { documents: [rand(128)], retained: rand(128) }); break;
    case 12: branch(pick(['startOp', 'compare', 'local' + rand(8)]), rand(128)); break;
    case 13: stamp(!!rand(2), !!rand(2), !!rand(2), pick(['', 'path' + rand(128)]),
      pick([undefined, 'name' + rand(128)])); break;
  }
}

console.error('Node oracle: ' + cases.length + ' cases (' + fixed + ' fixed LMAPWXWY-T1); KD-1 ' + cuts +
  ' surrogate cuts; KD-2 4 inherited-key probes; KD-3 ' + orders +
  ' reordered merges; KD-4 2 lone-surrogate probes');
process.stdout.write(JSON.stringify(cases));
