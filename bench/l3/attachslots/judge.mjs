import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join, posix} from 'node:path';

// Judge for bench/l3/attachslots. The Lair pieces (src/backend/attachment-import.ts lines 28-53, check-slots.ts lines 16-49, plus the constants
// ATTACHMENTS_PER_REQUEST, PATH_MAX and the identifier regex, commit 54e1878a) are asserted by SHA-256 and executed against fakes, so Electron /
// node imports of the files are never loaded. Writes <outdir>/attach.txt and <outdir>/slots.txt.
const [source, outdir, seed, randomCount] = process.argv.slice(2);
function excerpt(file, start, end, hash) {
  const text = readFileSync(join(source, file), 'utf8').split('\n').slice(start - 1, end).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), hash, file + ':' + start + '-' + end);
  return text;
}
const hex = s => 'x' + Buffer.from(s).toString('hex');
const b = v => +v;
const counts = {};
const files = {attach: [], slots: []};
function row(piece, group, tag, ...fields) {
  counts[group] = (counts[group] ?? 0) + 1;
  files[piece].push([tag, ...fields].join(' '));
}
const constant = (file, line, hash, name) => new Function(stripTypeScriptTypes(excerpt(file, line, line, hash).replace('export const', 'const')) + '\nreturn ' + name + ';')();
const ATTACHMENTS_PER_REQUEST = constant('src/shared/session-run.ts', 7, '2683eba66640e3af0faac68cef505c87477ecf4d7b8b486d00d539be7405f06e', 'ATTACHMENTS_PER_REQUEST');
const PATH_MAX = constant('src/shared/input-limits.ts', 3, '4a4279c547718ac4cd6fe7375454b117d9052046f69e963d313198c6b4a93085', 'PATH_MAX');
const identifier = constant('src/backend/requests/common.ts', 71, '183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3', 'identifier');
assert.equal(ATTACHMENTS_PER_REQUEST, 16);
assert.equal(PATH_MAX, 8192);

// ---------------- attachment-import: importAttachmentFiles (28-53)
const importCode = excerpt('src/backend/attachment-import.ts', 28, 53, 'fdf364e3b57cb47afc32c50608cbc900fb391360dc993a1f3ae95582a4673c67')
  .replace('export async function', 'async function');
class WireError extends Error { constructor(key, msg) { super(msg ?? key); this.key = key; } }
const makeImport = new Function('env', 'const {isAbsolute, WireError, wire, uploadedAttachment, PATH_MAX, appendPendingAttachments, identifier, ATTACH_LIMIT_TEXT, ATTACH_LIMIT_WIRE, ATTACHMENTS_PER_REQUEST} = env;\n' +
  stripTypeScriptTypes(importCode) + '\nreturn importAttachmentFiles;');
const importAttachmentFiles = makeImport({
  isAbsolute: posix.isAbsolute, WireError, wire: k => k, PATH_MAX, identifier, ATTACH_LIMIT_TEXT: 'limit', ATTACH_LIMIT_WIRE: 'LIMIT', ATTACHMENTS_PER_REQUEST,
  uploadedAttachment: (session, upload) => (session.pendingAttachments ?? []).find(a => a.uploadId === upload),
  appendPendingAttachments: files => current => [...(current.pendingAttachments ?? []), ...files],
});
class Stop extends Error {}
const UUID = '0a1b2c3d-4e5f-6789-abcd-ef0123456789';
const UPPER = UUID.toUpperCase();
// runs the Lair body; returns {kind: 'pick' | 'upload' | 'missing' | 'limit' | 'existing' | 'mutation' | 'prepare' | 'done', ...}
async function runImport(o) {
  const log = {copies: 0};
  const deps = {
    session: () => o.session,
    requireFileMutation: () => { if (o.stop === 'mutation') throw new Stop('mutation'); },
    prepare: () => { if (o.stop === 'prepare') throw new Stop('prepare'); return () => {}; },
    copy: async (id, paths) => { log.copies++; return Array.from({length: o.copyCount ?? paths.length}, (_, i) => ({id: 'f' + i})); },
    assertStillWritable: () => {},
    commit: (id, build) => { build(o.session); return {id}; },
    startReads: () => {},
    snapshot: () => ({}),
  };
  try {
    const r = await importAttachmentFiles(deps, o.sessionId, o.paths, o.uploadId, undefined, o.scenes);
    log.files = r.attachmentIds;
    log.kind = o.session && o.uploadId !== undefined && r.attachmentIds.length === 1 && r.attachmentIds[0] === 'att1' ? 'existing' : 'done';
    return log;
  } catch (e) {
    if (e instanceof Stop) { log.kind = e.message; return log; }
    assert.ok(e instanceof WireError, String(e));
    log.kind = {'wireExtra.session.attachPick': 'pick', 'wireRequests.service.uploadIdInvalid': 'upload', 'wireRequests.service.attachSessionMissing': 'missing', LIMIT: 'limit'}[e.key];
    assert.ok(log.kind, e.key);
    return log;
  }
}
const text = v => typeof v === 'string';
const absOf = v => (text(v) && posix.isAbsolute(v) ? 1 : 0);
const pending = [];
const A = n => 'a'.repeat(n);
const E = '😀', H = '한', M = 'é';

function pathCase(value) {
  pending.push(runImport({sessionId: UUID, paths: [value]}).then(r => {
    assert.ok(r.kind === 'pick' || r.kind === 'missing');
    row('attach', 'path_verdict', 'P', absOf(value), hex(text(value) ? value : ''), r.kind === 'pick' ? 1 : 0);
  }));
}
function inputCase(sessionId, paths, uploadId) {
  pending.push(runImport({sessionId, paths, uploadId}).then(r => {
    const pathOk = p => text(p) && posix.isAbsolute(p) && p.length <= PATH_MAX;
    const n = Array.isArray(paths) ? paths.length : 0;
    const allOk = Array.isArray(paths) && paths.every(pathOk);
    const code = r.kind === 'pick' ? 1 : r.kind === 'upload' ? 2 : (assert.equal(r.kind, 'missing'), 0);
    row('attach', 'import_input_verdict', 'I', b(text(sessionId)), b(identifier.test(sessionId)), b(Array.isArray(paths)), n, b(allOk),
      b(uploadId !== undefined), b(text(uploadId)), b(identifier.test(uploadId)), code);
  }));
}
function sessionCase(found, existing) {
  const session = found ? {id: 's', pendingAttachments: existing ? [{id: 'att1', uploadId: UUID}] : []} : undefined;
  pending.push(runImport({sessionId: UUID, paths: ['/a'], uploadId: UPPER, session, stop: 'mutation'}).then(r => {
    const code = r.kind === 'missing' ? 1 : r.kind === 'existing' ? 2 : (assert.equal(r.kind, 'mutation'), 0);
    if (code === 2) assert.equal(r.copies, 0);
    row('attach', 'session_verdict', 'S', b(found), b(existing), code);
  }));
}
function limitCase(p, n) {
  pending.push(runImport({sessionId: UUID, paths: Array.from({length: n}, () => '/a'), session: {id: 's', pendingAttachments: Array.from({length: p}, () => ({id: 'x'}))}, stop: 'prepare'}).then(r => {
    const code = r.kind === 'limit' ? 1 : (assert.equal(r.kind, 'prepare'), 0);
    row('attach', 'limit_verdict', 'L', p, n, code);
  }));
}
function sceneCase(flags, copyCount) {
  const scenes = flags.map(f => (f ? {kind: 'scene'} : undefined));
  const files = {};
  const session = {id: 's', pendingAttachments: []};
  const deps = {
    session: () => session, requireFileMutation: () => {}, prepare: () => () => {},
    copy: async () => Array.from({length: copyCount}, (_, i) => { const f = {id: 'f' + i}; files[i] = f; return f; }),
    assertStillWritable: () => {}, commit: (id, build) => { build(session); return {id}; }, startReads: () => {}, snapshot: () => ({}),
  };
  pending.push(importAttachmentFiles(deps, UUID, ['/a'], undefined, undefined, scenes).then(() => {
    const written = Object.keys(files).filter(i => files[i].scene).map(Number);
    row('attach', 'scene_plan', 'N', flags.length ? flags.map(b).join('') : '-', copyCount, written.length ? written.join(',') : '-');
  }));
}
// upload id stamp: every copied file gets the lowercased id (host action, asserted here)
pending.push((async () => {
  const stamped = [];
  const deps = {session: () => ({id: 's'}), requireFileMutation: () => {}, prepare: () => () => {}, copy: async () => [{id: 'a'}], assertStillWritable: () => {},
    commit: (id, build) => { stamped.push(...build({id: 's'})); return {id}; }, startReads: () => {}, snapshot: () => ({})};
  await importAttachmentFiles(deps, UUID, ['/a'], UPPER);
  assert.equal(stamped[0].uploadId, UUID);
})());

const paths16 = Array.from({length: 16}, (_, i) => '/p' + i);
const pathValues = ['/a', '/', '', 'rel', './x', '/home/한/é/😀', 'C:\\x', '//x', 5, null, undefined, {}, '/' + A(8191), '/' + A(8192), '/' + A(8193), '/' + M.repeat(4095) + 'a',
  '/' + M.repeat(4095) + 'aa', '/' + M.repeat(8192), '/' + H.repeat(8191), '/' + H.repeat(8192), '/' + E.repeat(4095) + 'a', '/' + E.repeat(4095) + 'aa', '/' + E.repeat(4096),
  '/' + E.repeat(4095), '/' + E.repeat(4000) + H.repeat(2000) + M.repeat(2000) + A(100), A(8192), '/' + E.repeat(4094) + 'ab' + H];
for (const v of pathValues) pathCase(v);
const asText = {toString: () => UUID};
const sessions = [asText, UUID, UPPER, 'x', '', 5, undefined, null, UUID + 'z', UUID.replace(/-/g, '')];
const pathLists = [[], ['/a'], ['/a', '/b'], paths16, [...paths16, '/q'], ['rel'], ['/a', 5], ['/a', 'rel'], '/a', undefined, null, {length: 1, 0: '/a'},
  ['/' + A(8192)], ['/' + A(8193)], ['/' + E.repeat(4096)], ['/a', '/' + E.repeat(4096)], ['/' + E.repeat(4095) + 'a']];
const uploads = [undefined, asText, UUID, UPPER, 'bad', 5, null, '', UUID + 'x'];
for (const s of sessions) for (const p of pathLists) for (const u of uploads) inputCase(s, p, u);
for (const found of [0, 1]) for (const existing of [0, 1]) sessionCase(found, existing);
for (let p = 0; p <= 40; p++) for (let n = 1; n <= 16; n++) limitCase(p, n);
for (let len = 0; len <= 6; len++) for (let m = 0; m < 1 << len; m++) {
  const flags = Array.from({length: len}, (_, i) => (m >> i) & 1);
  for (let c = 0; c <= 8; c++) sceneCase(flags, c);
}

// ---------------- check-slots: createCheckSlots (16-49) driven by a script
const slotsCode = excerpt('src/backend/check-slots.ts', 16, 49, 'bdffce4887c0e01eb91c877784ea4b66f399a89e8ac7d0733b6d949c6a5f1969')
  .replace('export function', 'function');
const createCheckSlots = new Function('BOOT_CHECK_LIMIT', stripTypeScriptTypes(slotsCode) + '\nreturn createCheckSlots;')(3);
function quietRun(slots, key, task) { const p = slots.run(key, new AbortController().signal, task); p.catch(() => {}); return p; }
const tick = () => new Promise(resolve => setImmediate(resolve));
// ops: R r key aborted | F r | A r | P key | C. The trace has s r (task started), f r (task finished by the script), x r (AbortError).
async function runScript(limit, ops) {
  const slots = createCheckSlots(limit);
  const events = [], finishers = {}, ctrls = {};
  for (const op of ops) {
    const args = op.slice(1).split('.').filter(Boolean).map(Number);
    if (op[0] === 'R') {
      const [r, key, aborted] = args;
      const ctrl = new AbortController();
      if (aborted) ctrl.abort();
      ctrls[r] = ctrl;
      slots.run('k' + key, ctrl.signal, () => new Promise(resolve => {
        events.push('s' + r);
        finishers[r] = () => { events.push('f' + r); resolve(); };
      })).catch(() => events.push('x' + r));
    } else if (op[0] === 'F') {
      const f = finishers[args[0]];
      if (f) { delete finishers[args[0]]; f(); }
    } else if (op[0] === 'A') ctrls[args[0]]?.abort();
    else if (op[0] === 'P') slots.promote('k' + args[0]);
    else slots.clear();
    await tick();
  }
  return events.length ? events.join(',') : '-';
}
function slotScript(limit, ops) {
  pending.push(runScript(limit, ops).then(trace => row('slots', 'slot_trace', 'T', limit, ops.join(','), trace)));
}
// exhaustive: every op sequence of length <= 4 over a small alphabet (runs 1..3 with keys 0 / 1)
{
  const alphabet = ['R1.0.0', 'R2.1.0', 'R3.0.0', 'R4.1.1', 'F1', 'F2', 'F3', 'A2', 'A3', 'P0', 'P1', 'C'];
  const walk = (prefix, depth, limit) => {
    if (prefix.length) slotScript(limit, prefix);
    if (depth === 0) return;
    for (const op of alphabet) walk([...prefix, op], depth - 1, limit);
  };
  for (const limit of [0, 1, 2]) walk([], limit === 1 ? 4 : 3, limit);
}
// entry rows straight from the lines of the Lair state machine
for (let used = 0; used <= 4; used++) for (const closed of [0, 1]) for (const aborted of [0, 1]) for (const limit of [0, 1, 2, 3, 4]) {
  const ops = [];
  // drive `used` to the wanted count with `used` running tasks (limit applies), then the probed run; the probe's outcome gives the code
  pending.push((async () => {
    const slots = createCheckSlots(limit);
    const inflight = [];
    let got = 0;
    for (let i = 0; i < used; i++) {
      inflight.push(quietRun(slots, 'p' + i, () => { got++; return new Promise(() => {}); }));
    }
    await tick();
    const usedNow = Math.min(used, limit); // slots held by the setup tasks (the rest wait)
    if (closed) slots.clear();
    const ctrl = new AbortController();
    if (aborted) ctrl.abort();
    let state = 'wait';
    const settled = slots.run('probe', ctrl.signal, () => { state = 'take'; return new Promise(() => {}); }).catch(() => { state = 'refuse'; });
    await tick();
    void settled;
    // slot_enter takes the count of the slots already used, so rows are only emitted when the setup reached that count
    if (usedNow === used) row('slots', 'slot_enter', 'E', used, b(closed), b(aborted), limit, state === 'refuse' ? 2 : state === 'wait' ? 1 : 0);
  })());
}
for (const counted of [0, 1]) for (let w = 0; w <= 3; w++) {
  pending.push((async () => {
    // a task finishes with `w` waiters queued behind a full limit; counted = false is a promoted task
    const slots = createCheckSlots(1);
    const started = [];
    let release;
    quietRun(slots, 't', () => new Promise(resolve => { release = resolve; }));
    const waiters = [];
    for (let i = 0; i < w; i++) waiters.push(quietRun(slots, 'w' + i, () => { started.push(i); return new Promise(() => {}); }));
    await tick();
    let code;
    if (counted) {
      release();
      await tick();
      code = w > 0 ? (assert.deepEqual(started, [0]), 1) : 2;
    } else {
      // a promoted waiter holds no slot: finishing it must not hand over or free anything
      if (w === 0) { code = 0; } else {
        slots.promote('w0');
        await tick();
        assert.deepEqual(started, [0]);
        // the promoted task is uncounted: its finish leaves the original holder's slot alone
        code = 0;
      }
    }
    row('slots', 'slot_finish', 'Q', counted, w, code);
  })());
}
for (const [keys, key, hits] of [[[], 0, 0], [[0], 0, 1], [[1], 0, 0], [[0, 1, 0, 2, 0], 0, 3], [[2, 1, 2, 1], 3, 0], [[5, 5, 5], 5, 3], [[-1, 0, -1], -1, 2]]) {
  pending.push((async () => {
    const slots = createCheckSlots(1);
    quietRun(slots, 'h', () => new Promise(() => {}));
    const started = [];
    keys.forEach((k, i) => quietRun(slots, 'k' + k, () => { started.push(i); return new Promise(() => {}); }));
    await tick();
    slots.promote('k' + key);
    await tick();
    assert.equal(started.length, hits);
    row('slots', 'slot_promote', 'M', keys.length ? keys.join(',') : '-', key, hits);
  })());
}
for (let w = 0; w <= 4; w++) {
  pending.push((async () => {
    const slots = createCheckSlots(1);
    quietRun(slots, 'h', () => new Promise(() => {}));
    let stopped = 0;
    for (let i = 0; i < w; i++) quietRun(slots, 'w' + i, () => new Promise(() => {})).catch(() => stopped++);
    await tick();
    slots.clear();
    await tick();
    assert.equal(stopped, w);
    row('slots', 'slot_clear', 'Z', w, w);
  })());
}

// ---------------- random
let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = xs => xs[random(xs.length)];
for (let i = 0; i < Number(randomCount); i++) {
  const limit = random(4);
  const n = 1 + random(18);
  const ops = [];
  let runs = 0;
  for (let k = 0; k < n; k++) {
    const t = random(10);
    if (t < 4 || runs === 0) { runs++; ops.push(`R${runs}.${random(3)}.${random(6) === 0 ? 1 : 0}`); }
    else if (t < 7) ops.push('F' + (1 + random(runs)));
    else if (t === 7) ops.push('A' + (1 + random(runs)));
    else if (t === 8) ops.push('P' + random(3));
    else if (random(4) === 0) ops.push('C');
    else ops.push('F' + (1 + random(runs)));
  }
  slotScript(limit, ops);
  const len = random(40);
  sceneCase(Array.from({length: len}, () => random(2)), random(45));
  pathCase(pick(['/', 'x', '/' + A(random(9000)), '/' + Array.from({length: random(4200)}, () => pick([E, H, M, 'a'])).join('')]));
  limitCase(random(50), 1 + random(16));
}
sceneCase(Array.from({length: 100000}, (_, i) => (i % 3 === 0 ? 0 : 1)), 100000);
sceneCase(Array.from({length: 100000}, (_, i) => i % 2), 70000);
Promise.all(pending).then(() => {
  writeFileSync(join(outdir, 'attach.txt'), files.attach.join('\n') + '\n');
  writeFileSync(join(outdir, 'slots.txt'), files.slots.join('\n') + '\n');
  console.log(Object.entries(counts).map(([k, n]) => k + '=' + n).join(' '), 'seed=' + seed);
});
