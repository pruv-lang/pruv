import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [source, seed, random] = process.argv.slice(2);
const backend = join(source, 'src/backend');
const lines = readFileSync(join(backend, 'lair-custom-skills.ts'), 'utf8').split('\n');
const id = readFileSync(join(backend, 'input-limits.ts'), 'utf8').split('\n')
  .find(line => line.startsWith('export const CUSTOM_SKILL_ID ='));
function section(start, end, first, last) {
  const slice = lines.slice(start - 1, end);
  if (!slice[0].includes(first) || slice.at(-1) !== last) {
    throw new Error('Pinned source anchors moved at line ' + start);
  }
  return slice.join('\n');
}
class WireError extends Error {}
const oracle = runInNewContext(stripTypeScriptTypes([
  id,
  section(15, 19, 'MAX_REGISTRATIONS_PER_PROJECT', 'export const SKILL_FOLDER_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;'),
  section(31, 108, 'function readCopy', '}'),
  section(240, 250, 'function projectSkillsDir', '}'),
  section(262, 271, 'function summarizeCustomSkills', '}'),
].join('\n').replace(/^export /gm, '')) + '\n({ SKILL_FOLDER_NAME, readCopy, isGlobalSkill, readLairCustomSkills, assertCustomSkillMetadataLimit, parseFrontmatter, projectSkillsDir, destForEngine, withinProject, summarizeCustomSkills })', {
  join, WireError, wire: key => key,
  // Host-provided answers, since the pinned slice has no accounts or path-compare module.
  validAccountId: key => key.startsWith('allowed'),
  withinPath: () => within, samePath: () => same,
});
let within = false;
let same = false;

const cases = [];
const str = value => Buffer.from(typeof value === 'string' ? value : '', 'utf8').toString('hex') || '-';
const bit = value => value ? 1 : 0;
function add(label, input, expected) {
  cases.push({ label, input: input.join(' '), expected: expected.map(String) });
}
const units = v => typeof v === 'string' ? v.length : 0;
function copyArgs(slot = {}) {
  return [str(slot.destPath), str(slot.contentHash), bit(Number.isSafeInteger(slot.directoryDev)), bit(Number.isSafeInteger(slot.directoryIno))];
}
function copyResult(slot) {
  return [bit(slot), bit(slot?.directoryDev !== undefined), bit(slot?.directoryIno !== undefined)];
}
const validCopy = { destPath: '/some/skill', contentHash: 'aF'.repeat(32), directoryDev: -4, directoryIno: 9007199254740992 };
const validRecord = { id: 'a-b-'.repeat(9), projectId: 'p', folderName: 'X.-_9', displayName: '🚀', registeredAt: '', engines: { claude: validCopy } };

function record(label, row) {
  const actual = oracle.readLairCustomSkills([row])[0];
  const slots = Object.entries(row.claudeAccountCopies ?? {});
  const engines = actual?.engines ?? {};
  add(label, ['record', str(row.id), str(row.folderName), bit(row.scope === 'global'), str(row.projectId), str(row.displayName),
    bit(row.enabled === undefined || typeof row.enabled === 'boolean'), bit(row.enabled === false), bit(typeof row.registeredAt === 'string'),
    ...copyArgs(row.engines?.claude), ...copyArgs(row.engines?.codex),
    str(row.claudeSkillKey), str(row.codexSkillPath), ...slots.flatMap(([key, slot]) => [bit(key.startsWith('allowed')), ...copyArgs(slot)])],
  actual ? [1, bit(oracle.isGlobalSkill(actual)), bit(engines.claude) + 2 * bit(engines.codex), bit(actual.enabled),
    ...copyResult(engines.claude), ...copyResult(engines.codex),
    bit(actual.claudeSkillKey), bit(actual.codexSkillPath),
    ...slots.flatMap(([key], i) => actual.claudeAccountCopies?.[key] ? [i, ...copyResult(actual.claudeAccountCopies[key])] : [])] : [0]);
}
function front(label, md, fallback) {
  const { displayName, claudeKey } = oracle.parseFrontmatter(md, fallback);
  // KD-1: if UTF-16 slice leaves an unpaired high surrogate, retain the preceding scalars.
  const scalarPrefix = s => s.replace(/[\uD800-\uDBFF]$/u, '');
  add(label, ['front', str(md), str(fallback)], [str(scalarPrefix(displayName)), str(scalarPrefix(claudeKey))]);
}
function summary(label, rows, project, include) {
  const actual = oracle.summarizeCustomSkills(rows, project, include);
  add(label, ['summary', bit(include), ...rows.flatMap(row =>
    [bit(row.scope === 'global'), bit(project !== undefined && row.projectId === project)])],
  [actual.length, ...actual.map(row => row.id)]);
}
for (const s of ['', '-', '.', '_', 'A', 'foo-bar_1.test', 'a'.repeat(128), 'a'.repeat(129), 'é', 'a\n', 'a\r', '0💡']) {
  add('folder', ['folder', str(s)], [bit(oracle.SKILL_FOLDER_NAME.test(s))]);
}
for (const path of ['', 'x', 'a'.repeat(4096), 'a'.repeat(4097), '🚀'.repeat(2048), '🚀'.repeat(2049)]) {
  for (const hash of [validCopy.contentHash, 'a'.repeat(63), 'g'.repeat(64), 'a'.repeat(64) + '\n']) {
    for (const [dev, ino] of [[0, -1], [1.5, '9'], [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER + 1]]) {
      const slot = {destPath: path, contentHash: hash, directoryDev: dev, directoryIno: ino};
      add('copy', ['copy', ...copyArgs(slot)], copyResult(oracle.readCopy(slot)));
    }
  }
}
for (const [field, values] of Object.entries({
  id: ['', 12, '-'.repeat(36), 'A'.repeat(36), 'g'.repeat(36), 'A'.repeat(37)],
  projectId: ['', null, 'é'.repeat(64), '🚀'.repeat(32), '🚀'.repeat(33)],
  folderName: [null, '.x', 'x.y', 'x'.repeat(129)],
  displayName: ['', null, '🚀'.repeat(100), '🚀'.repeat(101)],
  enabled: [undefined, null, false, true, 'true'],
  registeredAt: [undefined, null, ''],
  engines: [null, {}, {codex: validCopy}, {claude: validCopy, codex: validCopy}],
  claudeSkillKey: [null, '', 'x'.repeat(200), 'x'.repeat(201)],
  codexSkillPath: [null, '', 'x'.repeat(4096), 'x'.repeat(4097)],
})) {
  for (const v of values) {
    record(field, {...validRecord, [field]: v});
    record('global ' + field, {...validRecord, scope: 'global', [field]: v});
  }
}
const accounts = Object.fromEntries(Array.from({length: 67}, (_, i) =>
  [(i === 0 ? 'denied' : 'allowed') + i, i === 5 ? {destPath: '/no-hash'} : validCopy]));
record('ordered account cap', {...validRecord, scope: 'global', claudeAccountCopies: accounts});
record('project accounts ignored', {...validRecord, claudeAccountCopies: accounts});
record('codex-only accounts ignored', {...validRecord, scope: 'global', engines: {codex: validCopy}, claudeAccountCopies: accounts});

for (const n of [0, 64, 2047, 2048, 2049, 10000]) {
  let rejected = false;
  try { oracle.assertCustomSkillMetadataLimit(new Array(n)); }
  catch (error) {
    if (!(error instanceof WireError)) throw error;
    rejected = true;
  }
  add('metadata', ['limit', n], [bit(rejected)]);
}

for (const md of ['', 'name: ignored', '---name: inline', '---\r\nname: inline\r\n---tail', '\uFEFF---\nname: first\nname: second',
  '---\nname: "two words" # comment\n---\nname: ignored', '---\nname: "ab # cd"','---\nname: \uFEFF\u202Ffoo\u1680',
  '---\nname: x\u2028y', '---\nname: x\r', '---\nname: x\r\r\n', '---\nname: \u2028foo # x',
  '---\nname: #solo', '---\nname: ""', '---\nname: a#b', '---\nname: x\nname: \n',
  '---\nname: ' + 'a'.repeat(199) + '🚀', '---\nname: ' + '🚀'.repeat(110),
  '---\n' + '\n'.repeat(78) + 'name: last\nname: outside',
  '---\n' + '\n'.repeat(79) + 'name: outside']) {
  for (const fallback of ['fallback', 'a'.repeat(199) + '🚀', '']) front('front boundary', md, fallback);
}
for (const engine of ['claude', 'codex']) {
  for (const root of ['/', '/project', '/path with space/é', '/nested/child']) {
    add('path', ['path', bit(engine === 'claude'), str(root), str('skill')], [
      str(oracle.projectSkillsDir(engine, root)), str(oracle.destForEngine(engine, root, 'skill'))]);
  }
}
for (within of [false, true]) {
  for (same of [false, true]) {
    add('within', ['within', bit(within), bit(same)], [bit(oracle.withinProject('/project', '/target'))]);
  }
}
const rows = [undefined, 'global', 'project', 'future'].flatMap(scope =>
  ['p', 'q', undefined].map(projectId => ({...validRecord, scope, projectId})))
  .map((row, index) => ({...row, id: index}));
for (const project of [undefined, 'p', 'q', 'absent']) {
  for (const include of [false, true]) {
    summary('summary', rows, project, include);
    summary('empty summary', [], project, include);
  }
}
let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const tokens = ['hello', 'x#y', ' \t', '💡', '\u2029', '\u2000', '"', "'", ' #c', '\r', '--', ':', 'é', '\u0085', '\uFEFF'];
for (let i = 0; i < Number(random); i++) {
  const body = Array.from({length: rand(25)}, () => tokens[rand(tokens.length)]).join('');
  switch (i % 4) {
    case 0: front('random front', (rand(2) ? '\uFEFF' : '') + '---\nname: '+ body + '\r\n' + (rand(2) ? 'name: next\n' : ''), 'fallback'); break;
    case 1: record('random record', {...validRecord, scope: rand(2) ? 'global' : '', projectId: body, displayName: body, folderName: rand(2) ? 'valid' : body}); break;
    case 2: add('random folder', ['folder', str(body)], [bit(oracle.SKILL_FOLDER_NAME.test(body))]); break;
    case 3: summary('random summary', rows.filter(() => rand(2)).map((row, id) => ({...row, id})), ['p', 'q', undefined][rand(3)], !!rand(2)); break;
  }
}
console.log(JSON.stringify(cases));
