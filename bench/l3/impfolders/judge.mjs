import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

// Judge for bench/l3/impfolders. The Lair code (src/backend/imported-folders.ts lines 20-91, commit 54e1878a: importedByFolder, inspectImportedFolders,
// mapImportedFolders) is asserted by SHA-256 and executed against fakes (samePath is `a === b`, the maps / placeFolder / commitFolder / saveHead are host
// fakes), so node imports of the file are never loaded. Writes <outdir>/folders.txt.
const [source, outdir, seed, randomCount] = process.argv.slice(2);
const code = stripTypeScriptTypes(readFileSync(join(source, 'src/backend/imported-folders.ts'), 'utf8').split('\n').slice(19, 91).join('\n'));
assert.equal(createHash('sha256').update(readFileSync(join(source, 'src/backend/imported-folders.ts'), 'utf8').split('\n').slice(19, 91).join('\n')).digest('hex'),
  '4cbdb78d2fbc8eeec6380420aae558afa8bed894aaf144f8e643c1721de6a44e');
const lair = new Function('env', 'const {randomUUID, samePath} = env;\n' + code.replaceAll('export function', 'function') +
  '\nreturn {importedByFolder, inspectImportedFolders, mapImportedFolders};')({randomUUID: () => 'uuid', samePath: (a, b) => a === b});

const rows = [];
const counts = {};
function row(tag, ...fields) {
  counts[tag] = (counts[tag] ?? 0) + 1;
  rows.push([tag, ...fields].join(' '));
}
const list = xs => (xs.length ? xs.join(',') : '-');
const REASONS = {'실행이나 첨부 확인 중': 1, '위임 실행 중': 2, '이미 그 경로': 3, '저장하지 못함': 4};
const ISO = ms => new Date(ms).toISOString();

// ---------------- host fakes
// sessions: [{id, source, folderId, projectPath, importedAt, turns: [createdAt...]}]; opts: {folders: Set, root, active, preparing, delegating, saveFail, project, placeFail}
function build(sessions, opts = {}) {
  const map = new Map();
  for (const s of sessions) {
    map.set(s.id, {id: s.id, importedFrom: s.source === undefined ? undefined : {source: s.source, importedAt: s.importedAt ?? ISO(0)},
      folderId: s.folderId, projectPath: s.projectPath ?? '/p', noFolder: true, relocations: s.relocations,
      turns: (s.turns ?? []).map((createdAt, i) => ({id: 't' + i, createdAt}))});
  }
  const folders = new Map([...(opts.folders ?? [])].map(id => [id, {id, name: 'n' + id, path: opts.folderPath}]));
  const log = {commits: [], saved: []};
  const deps = {
    sessions: map, folders, workspacePath: () => opts.root ?? null,
    placeFolder: (place, name) => { if (opts.placeFail) throw new Error('place'); return {path: place.path, created: false, project: opts.project ? {id: 'p'} : undefined}; },
    commitFolder: (folder, placed) => { log.commits.push(folder.path); },
    active: {has: id => (opts.active ?? new Set()).has(id)},
    preparing: {has: id => (opts.preparing ?? new Set()).has(id)},
    delegationRuns: {values: () => [...(opts.delegating ?? [])].map(sessionId => ({sessionId}))},
    saveHead: next => { if ((opts.saveFail ?? new Set()).has(next.id)) throw new Error('save'); log.saved.push(next); },
    changed: () => {},
  };
  return {deps, map, log};
}
// the group slot of every included session in input order, from the real importedByFolder
function plan(deps, sessions) {
  const by = lair.importedByFolder(deps);
  const slotOf = new Map();
  let slot = 0;
  const ids = [];
  for (const [folderId, group] of by) { ids.push(folderId); for (const s of group) slotOf.set(s.id, slot); slot++; }
  const pairs = [];
  for (const s of sessions) if (slotOf.has(s.id)) pairs.push([s.id, slotOf.get(s.id)]);
  // sessions inside a group keep input order
  for (const [, group] of by) assert.deepEqual(group.map(s => s.id), pairs.filter(([id]) => group.some(g => g.id === id) && slotOf.get(id) === slotOf.get(group[0].id)).map(([id]) => id));
  return {by, ids, pairs, slotOf};
}

// ---------------- group_plan + inspect_counts
function groupCase(sessions, folderKnown, root) {
  const {deps} = build(sessions, {folders: new Set(folderKnown), root});
  const {ids, pairs, slotOf, by} = plan(deps, sessions);
  const wireIds = [];
  const wireOf = new Map();
  const idNum = f => { if (!wireOf.has(f)) wireOf.set(f, 100 + wireOf.size * 7); return wireOf.get(f); };
  const lairFlags = sessions.map(s => b(s.source === 'lair'));
  const knownFlags = sessions.map(s => b(!!s.folderId && folderKnown.includes(s.folderId)));
  const idFlags = sessions.map(s => (s.folderId ? idNum(s.folderId) : -1));
  const out = [];
  sessions.forEach((s, i) => { if (slotOf.has(s.id)) out.push(i, slotOf.get(s.id)); });
  out.push(...ids.map(idNum), ids.length);
  row('G', list(lairFlags), list(knownFlags), list(idFlags), list(out));
  // inspect: every included session's slot + the host samePath flag
  const slots = pairs.map(([, g]) => g);
  const atRoot = pairs.map(([id]) => b(!!root && sessions.find(s => s.id === id).projectPath === root));
  const rowsOut = lair.inspectImportedFolders(deps).folders;
  assert.equal(rowsOut.length, ids.length);
  row('I', list(slots), list(atRoot), ids.length, list(rowsOut.flatMap(r => [r.conversations, r.atRoot])));
  return by;
}
const b = v => +v;

// ---------------- mapImportedFolders ladder
function ladder(spec) {
  // spec: {active, preparing, delegating, same, used, save}; one session in folder f1, target /t
  const target = '/t';
  const s = {id: 's0', source: 'lair', folderId: 'f1', projectPath: spec.same ? target : '/p', importedAt: ISO(1000), turns: spec.used ? [ISO(500), ISO(2000)] : [ISO(500)]};
  const {deps, map, log} = build([s], {folders: ['f1'], active: new Set(spec.active ? ['s0'] : []), preparing: new Set(spec.preparing ? ['s0'] : []),
    delegating: spec.delegating ? ['s0'] : [], saveFail: new Set(spec.save ? ['s0'] : [])});
  const result = lair.mapImportedFolders(deps, [{folderId: 'f1', path: target}], true).results[0];
  const reason = result.skipped.length ? REASONS[result.skipped[0].reason] : 0;
  assert.ok(result.skipped.length <= 1);
  const next = map.get('s0');
  const recorded = (next.relocations ?? []).length > 0;
  assert.equal(result.changed, reason === 0 ? 1 : 0);
  return {reason, recorded, next, result};
}
for (let m = 0; m < 16; m++) {
  const spec = {active: m & 1, preparing: 0, delegating: (m >> 1) & 1, same: (m >> 2) & 1, used: (m >> 3) & 1};
  for (const prep of [0, 1]) {
    const r = ladder({...spec, active: prep ? 0 : spec.active, preparing: prep ? spec.active : 0});
    const code = r.reason !== 0 ? r.reason : r.recorded ? 5 : 4;
    row('V', spec.active, spec.delegating, spec.same, spec.used, code);
  }
}
{ // both active and preparing, and a save failure with every other flag
  const r = ladder({active: 1, preparing: 1}); row('V', 1, 0, 0, 0, r.reason);
}

// ---------------- used_verdict: Date.parse stays on the host (invalid import -> i64 max, invalid turn -> i64 min)
const MAXI = '9223372036854775807', MINI = '-9223372036854775808';
function usedCase(importedAt, turnTexts) {
  const s = {id: 's0', source: 'lair', folderId: 'f1', projectPath: '/p', importedAt, turns: turnTexts};
  const {deps, map} = build([s], {folders: ['f1']});
  lair.mapImportedFolders(deps, [{folderId: 'f1', path: '/t'}], true);
  const used = b((map.get('s0').relocations ?? []).length > 0);
  const ms = Date.parse(importedAt);
  row('U', Number.isNaN(ms) ? MAXI : ms, list(turnTexts.map(t => { const v = Date.parse(t); return Number.isNaN(v) ? MINI : v; })), used);
}
const D = '2026-05-01T10:00:00.000Z';
usedCase(D, []);
usedCase(D, [D]);
usedCase(D, ['2026-05-01T10:00:00.001Z']);
usedCase(D, ['2026-05-01T09:59:59.999Z']);
usedCase(D, ['2026-04-01T00:00:00Z', '2026-05-01T10:00:00.001Z', '2025-01-01T00:00:00Z']);
usedCase(D, ['nope', '']);
usedCase('garbage', ['2026-05-01T10:00:00Z', '2030-01-01T00:00:00Z']);
usedCase('', ['2030-01-01T00:00:00Z']);
usedCase('2026-05-01T19:00:00+09:00', ['2026-05-01T10:00:00Z']);
usedCase('2026-05-01T19:00:00+09:00', ['2026-05-01T10:00:01Z']);
usedCase(D, ['2026-05-01T10:00:00.5Z', 'bad']);
usedCase(D, Array.from({length: 20000}, (_, i) => ISO(Date.parse(D) - 1000 - i)).concat([ISO(Date.parse(D) + 1)]));
usedCase(D, Array.from({length: 20000}, (_, i) => ISO(Date.parse(D) - 1000 - i)));
usedCase('0001-01-01T00:00:00.000Z', ['0001-01-01T00:00:00.001Z']);

// ---------------- skip_rows: a sequence of session fates in one folder; skipped rows follow first appearance
function skipCase(fates) {
  const target = '/t';
  const sessions = fates.map((f, i) => ({id: 's' + i, source: 'lair', folderId: 'f1', projectPath: f === 3 ? target : '/p', importedAt: ISO(1000), turns: []}));
  const pick = code => new Set(fates.map((f, i) => (f === code ? 's' + i : null)).filter(Boolean));
  const {deps} = build(sessions, {folders: ['f1'], active: pick(1), delegating: pick(2), saveFail: pick(4)});
  const result = lair.mapImportedFolders(deps, [{folderId: 'f1', path: target}], true).results[0];
  assert.equal(result.changed, fates.filter(f => f === 0).length);
  row('K', list(fates.filter(f => f !== 0)), list(result.skipped.flatMap(r => [REASONS[r.reason], r.count])));
}
skipCase([]);
skipCase([0]);
skipCase([1]);
skipCase([4, 3, 2, 1]);
skipCase([3, 3, 1, 3, 0, 1, 2, 4, 4, 2]);
skipCase([0, 0, 2, 0, 2, 2]);
skipCase(Array.from({length: 5000}, (_, i) => (i * 7 + (i >> 3)) % 5));

// ---------------- item_verdict, link_verdict, relocation keep
function itemCase(repeated, known, has) {
  // reachable shapes: a known folder with / without imported sessions, an unknown folder (never has sessions)
  const sessions = known && has ? [{id: 's0', source: 'lair', folderId: 'f1', projectPath: '/p', turns: []}] : [];
  const {deps} = build(sessions, {folders: known ? ['f1'] : []});
  const items = repeated ? [{folderId: 'f1', path: '/t'}, {folderId: 'f1', path: '/t'}] : [{folderId: 'f1', path: '/t'}];
  const result = lair.mapImportedFolders(deps, items, true).results.at(-1);
  const code = result.failed === undefined ? 0 : result.failed.startsWith('같은') ? 1 : (assert.ok(result.failed.includes('찾을 수 없어')), 2);
  row('T', b(repeated), b(known), b(has), code);
}
for (const repeated of [false, true]) { itemCase(repeated, true, true); itemCase(repeated, true, false); itemCase(repeated, false, false); }
function linkCase(differs, project) {
  const s = {id: 's0', source: 'lair', folderId: 'f1', projectPath: '/p', turns: []};
  const {deps, log} = build([s], {folders: ['f1'], folderPath: differs ? '/old' : '/t', project});
  const result = lair.mapImportedFolders(deps, [{folderId: 'f1', path: '/t'}], true).results[0];
  const code = log.commits.length === 0 ? 0 : result.linked ? 2 : 1;
  assert.equal(result.linked === true, !!differs);
  row('N', b(differs), b(project), code);
}
for (const differs of [0, 1]) for (const project of [0, 1]) linkCase(differs, project);
{ // a folder without a path (null) differs from every target
  const s = {id: 's0', source: 'lair', folderId: 'f1', projectPath: '/p', turns: []};
  const {deps, log} = build([s], {folders: ['f1']});
  const result = lair.mapImportedFolders(deps, [{folderId: 'f1', path: '/t'}], true).results[0];
  assert.equal(log.commits.length, 1); assert.equal(result.linked, true);
}
for (let n = 0; n <= 45; n++) {
  const relocations = Array.from({length: n}, (_, i) => ({id: 'r' + i}));
  const s = {id: 's0', source: 'lair', folderId: 'f1', projectPath: '/p', importedAt: ISO(1000), turns: [ISO(2000)], relocations};
  const {deps, map} = build([s], {folders: ['f1']});
  lair.mapImportedFolders(deps, [{folderId: 'f1', path: '/t'}], true);
  const kept = map.get('s0').relocations;
  assert.equal(kept.at(-1).id, 'uuid');
  row('R', n, n + 1 - kept.length);
}

// ---------------- scenarios for group_plan / inspect_counts
const FOLDER_IDS = ['f1', 'f2', 'f3', 'f4', 'f5'];
groupCase([], []);
groupCase([{id: 'a', source: 'lair', folderId: 'f1'}], ['f1']);
groupCase([{id: 'a', source: 'lair', folderId: 'f1'}], []);
groupCase([{id: 'a', source: 'codex', folderId: 'f1'}, {id: 'b', folderId: 'f1'}], ['f1']);
groupCase([{id: 'a', source: 'lair', folderId: 'f2'}, {id: 'b', source: 'lair', folderId: 'f1'}, {id: 'c', source: 'lair', folderId: 'f2'},
  {id: 'd', source: 'lair', folderId: ''}, {id: 'e', source: 'lair'}, {id: 'f', source: 'lair', folderId: 'f9'}, {id: 'g', source: 'lair', folderId: 'f1'}], ['f1', 'f2'], '/r');
groupCase(Array.from({length: 3000}, (_, i) => ({id: 's' + i, source: 'lair', folderId: FOLDER_IDS[(i * 7) % 3], projectPath: i % 4 === 0 ? '/r' : '/p'})), FOLDER_IDS, '/r');

// ---------------- random
let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pickOne = xs => xs[random(xs.length)];
for (let i = 0; i < Number(randomCount); i++) {
  const n = random(40);
  const known = FOLDER_IDS.filter(() => random(4) !== 0);
  const sessions = Array.from({length: n}, (_, k) => ({id: 's' + k, source: pickOne(['lair', 'lair', 'lair', 'codex', undefined]),
    folderId: pickOne([...FOLDER_IDS, '', undefined]), projectPath: pickOne(['/p', '/r', '/q'])}));
  groupCase(sessions, known, pickOne([null, '/r', '/p']));
  skipCase(Array.from({length: random(30)}, () => random(5)));
  const base = Date.parse(D);
  usedCase(random(8) === 0 ? 'bad' : ISO(base + random(5) - 2), Array.from({length: random(8)}, () => (random(8) === 0 ? 'bad' : ISO(base + random(7) - 3))));
}
writeFileSync(join(outdir, 'folders.txt'), rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([k, n]) => k + '=' + n).join(' '), 'seed=' + seed);
