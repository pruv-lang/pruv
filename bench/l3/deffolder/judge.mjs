import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact ec8f9b03 source lines of src/backend/project-default-folder.ts (escapes keep the Korean text).
const excerpts = [
  ["src/backend/project-default-folder.ts", 17, [
    "const LINE_SEPARATORS = [String.fromCharCode(0x2028), String.fromCharCode(0x2029)];",
  ]],
  ["src/backend/project-default-folder.ts", 20, [
    "export function defaultFolderName(projectName: string): string {",
    "  let text = projectName.normalize('NFC').replace(/[\\u0000-\\u001f\\u007f-\\u009f]/g, ' ');",
    "  for (const separator of LINE_SEPARATORS) text = text.split(separator).join(' ');",
    "  return text.trim().slice(0, 60).trim() || '\ud504\ub85c\uc81d\ud2b8';",
    "}",
  ]],
  ["src/backend/project-default-folder.ts", 27, [
    "function sameReal(candidate: string, ownerReal: () => string | null): boolean {",
    "  const owner = ownerReal();",
    "  if (owner === null) return false;",
    "  try { return samePath(canonicalPath(candidate), owner); } catch { return false; }",
    "}",
  ]],
  ["src/backend/project-default-folder.ts", 38, [
    "export function defaultFolderFor(owner: Project, folders: ReadonlyMap<string, SessionFolder> | Iterable<SessionFolder>, now: string, projects: ReadonlyMap<string, Project>): DefaultFolderPick {",
    "  const isMap = folders instanceof Map;",
    "  // \ubaa9\ub85d(Map \uc774 \uc544\ub2cc \uc785\ub825)\uc740 \ud55c \ubc88\ub9cc \ub3c4\ub294 \uac12\uc77c \uc218 \uc788\uc5b4 \ud55c \ubc88 \ud3bc\uce5c\ub2e4. Map \uc740 \ud3bc\uce58\uc9c0 \uc54a\ub294\ub2e4.",
    "  const list: readonly SessionFolder[] | null = isMap ? null : [...folders as Iterable<SessionFolder>];",
    "  const each = (): Iterable<SessionFolder> => isMap ? (folders as ReadonlyMap<string, SessionFolder>).values() : list as readonly SessionFolder[];",
    "  if (owner.defaultFolderId !== undefined) {",
    "    const existing = isMap ? (folders as ReadonlyMap<string, SessionFolder>).get(owner.defaultFolderId) : (list as readonly SessionFolder[]).find(item => item.id === owner.defaultFolderId);",
    "    if (existing) return { folder: existing, created: false, linked: null };",
    "  }",
    "  // \ub2e4\ub978 \ud504\ub85c\uc81d\ud2b8\uac00 \uae30\ubcf8\uc73c\ub85c \uc4f0\ub294 \ud3f4\ub354\ub294 \ud6c4\ubcf4\uc5d0\uc11c \ube80\ub2e4. \uccab \ub2e8\uacc4\uac00 \uc2e4\ud328\ud588\uc744 \ub54c\ub9cc \ud6d1\ub294\ub2e4.",
    "  const taken = new Set<string>();",
    "  for (const project of projects.values()) if (project.id !== owner.id && project.defaultFolderId !== undefined) taken.add(project.defaultFolderId);",
    "  const earlier = (a: SessionFolder, b: SessionFolder | null): boolean => b === null || a.createdAt < b.createdAt || (a.createdAt === b.createdAt && a.id < b.id);",
    "  let exact: SessionFolder | null = null;",
    "  for (const item of each()) {",
    "    if (item.path === undefined || taken.has(item.id)) continue;",
    "    if (samePath(item.path, owner.path) && earlier(item, exact)) exact = item;",
    "  }",
    "  let real: string | null | undefined;",
    "  const ownerReal = (): string | null => {",
    "    if (real === undefined) { try { real = canonicalPath(owner.path); } catch { real = null; } }",
    "    return real;",
    "  };",
    "  let byReal: SessionFolder | null = null;",
    "  // \ubb38\uc790\uc5f4\ub85c \uc77c\uce58\ud55c \ud6c4\ubcf4\uac00 \uc5c6\uc744 \ub54c\ub9cc \uc2e4\uc81c \uacbd\ub85c\ub97c \ube44\uad50\ud55c\ub2e4.",
    "  if (exact === null) {",
    "    for (const item of each()) {",
    "      if (item.path === undefined || taken.has(item.id)) continue;",
    "      if (earlier(item, byReal) && sameReal(item.path, ownerReal)) byReal = item;",
    "    }",
    "  }",
    "  const found = exact ?? byReal;",
    "  if (found) return { folder: found, created: false, linked: { ...owner, defaultFolderId: found.id } };",
    "  const name = defaultFolderName(owner.name);",
    "  const folder: SessionFolder = { id: randomUUID(), name, path: owner.path, auto: true, createdAt: now };",
    "  return { folder, created: true, linked: { ...owner, defaultFolderId: folder.id } };",
    "}",
  ]],
];

const sourceLines = readFileSync(joinPath(lair, 'src/backend/project-default-folder.ts'), 'utf8').split(/\r?\n/);
const pieces = new Map(excerpts.map(([file, first, lines]) => {
  lines.forEach((line, i) => assert.equal(sourceLines[first - 1 + i], line, file + ':' + (first + i)));
  return [first, lines.join('\n')];
}));
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

// Host facts are fakes. samePath ignores case and trailing slashes; canonicalPath resolves a few links and throws for /bad.
const normalPath = path => path.replace(/\/+$/, '').toLowerCase();
const samePath = (a, b) => normalPath(a) === normalPath(b);
const REAL = new Map([['/p/link', '/p/real'], ['/p/real', '/p/real'], ['/q/x', '/q/y'], ['/q/y', '/q/y'], ['/r/a', '/r/b']]);
const canonicalPath = path => { if (path.startsWith('/bad')) throw new Error('ENOENT'); return REAL.get(path) ?? path; };
let uuidCount = 0;
const randomUUID = () => 'uuid-' + (++uuidCount);

const order = [17, 20, 27, 38];
const code = order.map(first => pieces.get(first)).join('\n').replace(/^export /gm, '');
const L = new Function('randomUUID', 'canonicalPath', 'samePath',
  strip(code) + '\nreturn { defaultFolderName, defaultFolderFor };')(randomUUID, canonicalPath, samePath);
const rootText = readFileSync(new URL('./root.pruv', import.meta.url), 'utf8');
assert.ok(rootText.includes('return 60;'));
const FALLBACK = '프로젝트';

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const row = (...values) => values.join('\t');
const flag = x => x ? 1 : 0;
const csv = list => list.length ? list.join(',') : '-';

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

// defaultFolderFor: the host flags every folder (path set, taken by another project, exact path match, real path match).
const NOW = '2026-12-06T00:00:00.000Z';
function pickCase(label, owner, folders, projects, asMap) {
  const input = asMap ? new Map(folders.map(f => [f.id, f])) : folders;
  const projectMap = new Map(projects.map(p => [p.id, p]));
  const result = L.defaultFolderFor(owner, input, NOW, projectMap);
  let expected;
  if (result.created) {
    expected = -1;
    assert.equal(result.folder.path, owner.path, label);
    assert.equal(result.folder.name, L.defaultFolderName(owner.name), label);
    assert.equal(result.linked.defaultFolderId, result.folder.id, label);
  } else {
    const index = folders.indexOf(result.folder);
    assert.ok(index >= 0, label);
    const kind = result.linked === null ? 0 : samePath(result.folder.path, owner.path) ? 1 : 2;
    if (kind) assert.equal(result.linked.defaultFolderId, result.folder.id, label);
    expected = index * 4 + kind;
  }
  const takenIds = new Set([...projectMap.values()].filter(p => p.id !== owner.id && p.defaultFolderId !== undefined).map(p => p.defaultFolderId));
  const hasPath = folders.map(f => flag(f.path !== undefined));
  const taken = folders.map(f => flag(takenIds.has(f.id)));
  const eligible = folders.map((f, i) => hasPath[i] && !taken[i]);
  const exact = folders.map((f, i) => flag(eligible[i] && samePath(f.path, owner.path)));
  let ownerReal = null;
  try { ownerReal = canonicalPath(owner.path); } catch { ownerReal = null; }
  const anyExact = exact.some(Boolean);
  const real = folders.map((f, i) => {
    if (anyExact || !eligible[i] || ownerReal === null) return 0;
    try { return flag(samePath(canonicalPath(f.path), ownerReal)); } catch { return 0; }
  });
  const defaultIndex = owner.defaultFolderId === undefined ? -1 : folders.findIndex(f => f.id === owner.defaultFolderId);
  const ends = list => { let total = 0; return list.map(x => total += Buffer.byteLength(x)); };
  const created = folders.map(f => f.createdAt);
  const ids = folders.map(f => f.id);
  assert.ok([...created, ...ids].every(x => /^[\x20-\x7e]*$/.test(x)), label);
  add(label, row('P', defaultIndex, csv(hasPath), csv(taken), csv(exact), csv(real),
    hex(created.join('')), csv(ends(created)), hex(ids.join('')), csv(ends(ids))), expected, Number);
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
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts (' + cutPairs + ' cut-pair names)');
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
