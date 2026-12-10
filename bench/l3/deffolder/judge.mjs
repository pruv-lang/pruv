import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// The judged TS is src/backend/project-default-folder.ts at Lair dc75b4738: run.py cuts the line ranges (asserted by
// number and sha256) into `pieces`; nothing of it is written here.
const [pieces, seed, count, runner, lane] = process.argv.slice(2);
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

// Host facts are fakes. samePath ignores case and trailing slashes; canonicalPath resolves a few links and throws for /bad.
const normalPath = path => path.replace(/\/+$/, '').toLowerCase();
const samePath = (a, b) => normalPath(a) === normalPath(b);
const REAL = new Map([['/p/link', '/p/real'], ['/p/real', '/p/real'], ['/q/x', '/q/y'], ['/q/y', '/q/y'], ['/r/a', '/r/b']]);
const canonicalPath = path => { if (path.startsWith('/bad')) throw new Error('ENOENT'); return REAL.get(path) ?? path; };
let uuidCount = 0;
const randomUUID = () => 'uuid-' + (++uuidCount);

const code = readFileSync(pieces, 'utf8').replace(/^export /gm, '');
const L = new Function('randomUUID', 'canonicalPath', 'samePath',
  strip(code) + '\nreturn { defaultFolderName, defaultFolderFor };')(randomUUID, canonicalPath, samePath);
const rootText = readFileSync(new URL('./root.pruv', import.meta.url), 'utf8');
assert.ok(rootText.includes('const NAME_UNITS: usize = 60;'));
const FALLBACK = '프로젝트';

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const row = (...values) => values.join('\t');
const flag = x => x ? '1' : '0';
const csv = list => list.length ? list.join(',') : '-';
const raw = text => Buffer.from(text).toString('hex');

let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];

// defaultFolderName: the host passes the NFC form (LG-19, KD-1); texts are well formed (a lone surrogate cannot be a
// UTF-8 str: LMAPKJ-C1, KD-3). When Lair's `slice(0, 60)` cuts a pair it keeps a lone high surrogate; the port keeps
// whole code points (KD-2), so the expectation drops that surrogate and trims again.
let cutPairs = 0;
function nameCase(label, name) {
  assert.ok(name.isWellFormed(), label);
  const nfc = name.normalize('NFC');
  let expected = L.defaultFolderName(name);
  if (!expected.isWellFormed()) {
    assert.equal(expected.length > 0 && (expected.charCodeAt(expected.length - 1) & 0xfc00), 0xd800, label);
    expected = expected.slice(0, -1).trim() || FALLBACK;
    cutPairs++;
  }
  add(label, row('N', hex(nfc)), expected, field => Buffer.from(field, 'hex').toString());
}
const trimSet = [' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ',
  ' ', ' ', ' ', ' ', '　', '﻿', ' ', ' ', '\t', '\n', '\r', '\u000b', '\u000c'];
const notTrim = ['᠎', '​', '‌', '‍', '⁠', '¡', '‐', '、', '￾'];
const controls = [...Array(32).keys(), 127, ...Array.from({ length: 33 }, (_, i) => 128 + i)].map(c => String.fromCharCode(c));
const word = ['a', 'Z', '9', 'é', '한', '글', '中', '\u{1f600}', '\u{10000}', '\u{2f800}', '-', '_', '.', '/'];
nameCase('empty', '');
nameCase('plain', 'my project');
for (const c of trimSet) {
  nameCase('lead/' + c.codePointAt(0).toString(16), c + 'abc');
  nameCase('trail/' + c.codePointAt(0).toString(16), 'abc' + c);
  nameCase('inner/' + c.codePointAt(0).toString(16), 'a' + c + 'b');
  nameCase('only/' + c.codePointAt(0).toString(16), c.repeat(3));
  nameCase('both/' + c.codePointAt(0).toString(16), c + c + 'x y' + c + c);
}
for (const c of notTrim) {
  nameCase('lead keep/' + c.codePointAt(0).toString(16), c + 'abc');
  nameCase('trail keep/' + c.codePointAt(0).toString(16), 'abc' + c);
  nameCase('only keep/' + c.codePointAt(0).toString(16), c);
}
for (const c of controls) {
  nameCase('ctl lead/' + c.codePointAt(0).toString(16), c + 'abc');
  nameCase('ctl trail/' + c.codePointAt(0).toString(16), 'abc' + c);
  nameCase('ctl inner/' + c.codePointAt(0).toString(16), 'a' + c + c + 'b');
  nameCase('ctl only/' + c.codePointAt(0).toString(16), c);
  nameCase('ctl mix/' + c.codePointAt(0).toString(16), ' ' + c + 'x' + c + ' ');
}
for (const unit of ['a', 'é', '한', '\u{1f600}', '\u{10000}']) {
  for (const n of [1, 29, 30, 31, 58, 59, 60, 61, 62, 100]) {
    nameCase(`rep ${unit.codePointAt(0).toString(16)}x${n}`, unit.repeat(n));
    nameCase(`rep+pad ${unit.codePointAt(0).toString(16)}x${n}`, ' ' + unit.repeat(n) + ' ');
    nameCase(`rep+tail ${unit.codePointAt(0).toString(16)}x${n}`, unit.repeat(n) + '   ');
  }
}
for (const lead of [57, 58, 59, 60, 61]) for (const pad of ['', ' ', '　', '\u0001', ' ']) {
  nameCase(`cut ${lead}${pad.codePointAt(0)}`, 'a'.repeat(lead) + pad + '\u{1f600}b' + pad + 'c');
  nameCase(`cut-blank ${lead}${pad.codePointAt(0)}`, 'a'.repeat(lead) + pad.repeat(3) + 'zz');
  nameCase(`cut-pair ${lead}${pad.codePointAt(0)}`, 'a'.repeat(lead) + '\u{1f600}\u{1f600}' + pad);
}
nameCase('nfd', '한글');
nameCase('nfd long', '한'.repeat(30));
nameCase('combining', 'é'.repeat(40));
for (let i = 0; i < Number(count) * 3; i++) {
  const parts = pick([word, [...word, ...trimSet], [...word, ...controls], [...word, ...trimSet, ...controls, ...notTrim], ['a', ' ', '\u{1f600}'], ['a', '　', '\u0001']]);
  const size = pick([0, 1, 3, 10, 40, 58, 59, 60, 61, 62, 90]);
  let text = '';
  for (let k = 0; k < size; k++) text += pick(parts);
  nameCase('random name/' + i, text);
}

// defaultFolderFor: the host gives each folder as id, createdAt, path set, exact path match, real path match, plus the
// owner's defaultFolderId and the other projects' default ids. TS `{ linked: null }` is Existing, a linked folder is
// Exact or Real by how its path matches, `created` is Create.
const NOW = '2026-12-06T00:00:00.000Z';
function pickCase(label, owner, folders, projects, asMap) {
  const input = asMap ? new Map(folders.map(f => [f.id, f])) : folders;
  const projectMap = new Map(projects.map(p => [p.id, p]));
  const result = L.defaultFolderFor(owner, input, NOW, projectMap);
  let expected;
  if (result.created) {
    expected = 'C';
    assert.equal(result.folder.path, owner.path, label);
    assert.equal(result.folder.name, L.defaultFolderName(owner.name), label);
    assert.equal(result.linked.defaultFolderId, result.folder.id, label);
  } else {
    const index = folders.indexOf(result.folder);
    assert.ok(index >= 0, label);
    const kind = result.linked === null ? 'E' : samePath(result.folder.path, owner.path) ? 'X' : 'R';
    if (kind !== 'E') assert.equal(result.linked.defaultFolderId, result.folder.id, label);
    expected = kind + index;
  }
  const takenIds = [...projectMap.values()].filter(p => p.id !== owner.id && p.defaultFolderId !== undefined).map(p => p.defaultFolderId);
  let ownerReal = null;
  try { ownerReal = canonicalPath(owner.path); } catch { ownerReal = null; }
  const real = f => {
    if (f.path === undefined || ownerReal === null) return false;
    try { return samePath(canonicalPath(f.path), ownerReal); } catch { return false; }
  };
  assert.ok(folders.every(f => /^[\x20-\x7e]*$/.test(f.createdAt + f.id)), label);
  const rows = folders.map(f => [raw(f.id), raw(f.createdAt),
    flag(f.path !== undefined) + flag(f.path !== undefined && samePath(f.path, owner.path)) + flag(real(f))].join(':'));
  add(label, row('P', owner.defaultFolderId === undefined ? '-' : 'k' + raw(owner.defaultFolderId), csv(rows),
    csv(takenIds.map(id => 'k' + raw(id)))), expected);
}
const folder = (id, path, createdAt = '2026-01-01T00:00:00.000Z') => ({ id, name: id, ...(path === undefined ? {} : { path }), createdAt });
const owner = (path, defaultFolderId, id = 'o') => ({ id, name: 'Owner', path, ...(defaultFolderId === undefined ? {} : { defaultFolderId }) });
for (const asMap of [false, true]) {
  const tag = asMap ? 'map' : 'list';
  pickCase('empty ' + tag, owner('/p/real'), [], [], asMap);
  pickCase('default reused ' + tag, owner('/p/real', 'b'), [folder('a', '/p/real'), folder('b', '/z')], [], asMap);
  pickCase('default reused no path ' + tag, owner('/p/real', 'b'), [folder('a', '/p/real'), folder('b')], [], asMap);
  pickCase('default missing ' + tag, owner('/p/real', 'gone'), [folder('a', '/p/real'), folder('b', '/z')], [], asMap);
  pickCase('exact ' + tag, owner('/p/real'), [folder('a', '/z'), folder('b', '/p/real'), folder('c', '/p/real/')], [], asMap);
  pickCase('exact earlier created ' + tag, owner('/p/real'), [folder('a', '/p/real', '2026-03-01'), folder('b', '/p/real', '2026-02-01')], [], asMap);
  pickCase('exact tie id ' + tag, owner('/p/real'), [folder('b', '/p/real'), folder('a', '/p/real')], [], asMap);
  pickCase('exact tie both ' + tag, owner('/p/real'), [folder('a', '/p/real'), folder('a2', '/P/REAL')], [], asMap);
  pickCase('exact taken ' + tag, owner('/p/real'), [folder('a', '/p/real'), folder('b', '/p/real')], [{ id: 'x', defaultFolderId: 'a' }], asMap);
  pickCase('exact taken by self ' + tag, owner('/p/real'), [folder('a', '/p/real'), folder('b', '/p/real')], [{ id: 'o', defaultFolderId: 'a' }], asMap);
  pickCase('all taken creates ' + tag, owner('/p/real'), [folder('a', '/p/real')], [{ id: 'x', defaultFolderId: 'a' }], asMap);
  pickCase('real match ' + tag, owner('/p/real'), [folder('a', '/z'), folder('b', '/p/link')], [], asMap);
  pickCase('real match earliest ' + tag, owner('/p/real'), [folder('a', '/p/link', '2026-05-01'), folder('b', '/p/link', '2026-04-01')], [], asMap);
  pickCase('real not used when exact ' + tag, owner('/p/real'), [folder('a', '/p/link', '2026-01-01'), folder('b', '/p/real', '2026-09-01')], [], asMap);
  pickCase('real owner link ' + tag, owner('/p/link'), [folder('a', '/p/real')], [], asMap);
  pickCase('real unresolved owner ' + tag, owner('/bad/x'), [folder('a', '/bad/y'), folder('b', '/p/link')], [], asMap);
  pickCase('real unresolved folder ' + tag, owner('/q/y'), [folder('a', '/bad/z'), folder('b', '/q/x')], [], asMap);
  pickCase('no path folders ' + tag, owner('/p/real'), [folder('a'), folder('b')], [], asMap);
  pickCase('no match creates ' + tag, owner('/p/real'), [folder('a', '/other')], [], asMap);
  pickCase('default taken still reused ' + tag, owner('/p/real', 'a'), [folder('a', '/p/real')], [{ id: 'x', defaultFolderId: 'a' }], asMap);
  pickCase('exact and real same folder ' + tag, owner('/p/real'), [folder('a', '/p/link', '2025-01-01'), folder('b', '/p/real')], [], asMap);
}
pickCase('list duplicate ids default', owner('/p/real', 'a'), [folder('a', '/z'), folder('a', '/p/real')], [], false);
pickCase('list duplicate ids taken', owner('/p/real'), [folder('a', '/p/real'), folder('b', '/p/real'), folder('a', '/p/real', '2025-01-01')], [{ id: 'x', defaultFolderId: 'a' }], false);
pickCase('list duplicate ids tie', owner('/p/real'), [folder('a', '/p/real'), folder('a', '/p/real')], [], false);
const dates = ['2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.001Z', '2026-01-02', '2025-12-31T23:59:59.999Z', '2026-01-01T00:00:00.000Z'];
const idPool = ['a', 'b', 'c', 'aa', 'ab', 'a-1', 'A', 'z9', 'id 1', '~', ''];
const pathPool = ['/p/real', '/P/REAL', '/p/real/', '/p/link', '/q/x', '/q/y', '/r/a', '/r/b', '/bad/x', '/other', '/p/real/sub', ''];
for (let i = 0; i < Number(count) * 2; i++) {
  const n = pick([0, 1, 2, 3, 5, 8, 14]);
  const asMap = next() % 3 === 0;
  const seen = new Set();
  const folders = Array.from({ length: n }, (_, k) => {
    let id = pick(idPool);
    if (asMap) { while (seen.has(id)) id += k; seen.add(id); }
    return folder(id, next() % 6 ? pick(pathPool) : undefined, pick(dates));
  });
  const projects = Array.from({ length: next() % 4 }, (_, k) => ({ id: pick(['o', 'x', 'y']) + (next() % 2 ? '' : k), ...(next() % 4 ? { defaultFolderId: pick(idPool) } : {}) }));
  const ownerPath = pick(['/p/real', '/p/link', '/q/y', '/r/b', '/bad/x', '/p/real/']);
  pickCase('random pick/' + i, owner(ownerPath, next() % 5 === 0 ? pick(idPool) : undefined), folders, projects, asMap);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from the pinned Lair ranges (' + cutPairs + ' cut-pair names)');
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
