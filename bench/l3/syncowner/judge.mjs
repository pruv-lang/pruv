// Runs the judged Lair functions (the ranges run.py cut by number and hash) with fake `within` / deps.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [cut, seed, count, runner, lane] = process.argv.slice(2);
const code = stripTypeScriptTypes(readFileSync(cut, 'utf8').replace(/^export /gm, ''));

// `within` is a host fact: the project path is the target or a parent directory of it.
const within = (root, target) => target === root || target.startsWith(root.endsWith('/') ? root : root + '/');
const L = new Function('within', code + '\nreturn { transferSyncOwner, stampSyncOwners };')(within);

const cases = [];
function add(label, op, field, expected) { cases.push({ label, input: op + '\t' + field, expected }); }
const csv = list => list.length ? list.join(',') : '-';
const flag = x => x ? 1 : 0;

let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];

// transferSyncOwner home project: the host passes UTF-16 lengths (KD-2) and the within flag per project.
function homeCase(label, projects, target) {
  const saved = [];
  const session = { id: 's', sync: { owner: 'old', ownerName: 'Old' } };
  L.transferSyncOwner({ projects: () => projects, saveHead: s => saved.push(s), forgetPlan: () => {}, changed: () => {} }, session, target, 'dev', 'Dev');
  assert.equal(saved.length, 1, label);
  const home = saved[0].projectId;
  const index = home === undefined ? -1 : projects.findIndex(p => p.id === home);
  assert.equal(saved[0].sync.originProjectName, index < 0 ? undefined : projects[index].name, label);
  assert.equal(session.projectId, home, label);
  add(label, 'H', csv(projects.map(p => p.path.length + ':' + flag(within(p.path, target)))), index < 0 ? '-' : String(index));
}
const proj = (id, path) => ({ id, name: 'name-' + id, path });
homeCase('home none empty', [], '/a/b');
homeCase('home none', [proj('a', '/x'), proj('b', '/y/z')], '/a/b');
homeCase('home one', [proj('a', '/a')], '/a/b');
homeCase('home exact', [proj('a', '/a/b')], '/a/b');
homeCase('home longest', [proj('a', '/a'), proj('b', '/a/b'), proj('c', '/a/b/c')], '/a/b/c/d');
homeCase('home longest middle', [proj('a', '/a'), proj('c', '/a/b/c'), proj('b', '/a/b')], '/a/b/c/d');
homeCase('home tie first', [proj('a', '/p/x'), proj('b', '/p/x/'), proj('c', '/p/x')], '/p/x/y');
homeCase('home tie later longer', [proj('a', '/p'), proj('b', '/p/'), proj('c', '/p/x')], '/p/x/y');
homeCase('home outside longer', [proj('a', '/p/xxxxxxxx'), proj('b', '/p')], '/p/x');
homeCase('home astral lengths', [proj('a', '/\u{1f600}'), proj('b', '/\u{1f600}\u{1f600}'), proj('c', '/p')], '/\u{1f600}\u{1f600}/z');
homeCase('home empty path', [proj('a', ''), proj('b', '/')], '/q');
const roots = ['/a', '/a/b', '/a/b/', '/a/c', '/a/b/c', '/z', '/', '/a/\u{1f600}', '/a/b/c/d'];
for (let i = 0; i < Number(count); i++) {
  const projects = Array.from({ length: next() % 9 }, (_, k) => proj('p' + k, pick(roots)));
  homeCase('random home/' + i, projects, pick(['/a/b/c/d/e', '/a/b/c', '/a/c/x', '/a/\u{1f600}/q', '/z/y', '/q', '/a/b', '/a/b/']));
}

// stampSyncOwners: one session is stamped (saveHead called) or skipped. The owner kind is the host's string compare,
// in Lair's order: this device first, then the previous device number.
function ownerCode(sync, deviceId, deviceName, previous) {
  if (!sync) return 'U';
  if (sync.owner === deviceId) return sync.ownerName === deviceName ? 's' : 'r';
  return sync.owner === previous ? 'P' : 'O';
}
function stampSessions(label, sessions, deviceId, deviceName, previous) {
  const saved = [];
  const rows = sessions.map(s => '' + flag(s.temporary) + flag(s.terminal) + ownerCode(s.sync, deviceId, deviceName, previous));
  L.stampSyncOwners({ sessions: () => sessions, saveHead: s => saved.push(s) }, deviceId, deviceName, previous);
  const stamped = sessions.map(s => saved.some(x => x.id === s.id) ? 'W' : 'S');
  for (const s of saved) { assert.equal(s.sync.owner, deviceId, label); assert.equal(s.sync.ownerName, deviceName, label); }
  return { rows, stamped };
}
function verdictCases(label, sessions, deviceId, deviceName, previous) {
  const copy = sessions.map(s => ({ ...s, ...(s.sync ? { sync: { ...s.sync } } : {}) }));
  const { rows, stamped } = stampSessions(label, copy, deviceId, deviceName, previous);
  add(label + ' batch', 'B', csv(rows), stamped.join(''));
  rows.forEach((r, i) => add(label + ' one/' + i, 'S', r, stamped[i]));
}
const base = (id, extra) => ({ id, ...extra });
const sy = (owner, ownerName) => ({ owner, ownerName });
const everything = [];
for (const temporary of [false, true]) for (const terminal of [false, true])
  for (const sync of [undefined, sy('dev', 'Dev'), sy('dev', 'Other'), sy('old', 'Dev'), sy('old', 'Old'), sy('other', 'Dev'), sy('other', 'Other'), sy(undefined, 'Dev'), sy('dev', undefined), {}])
    everything.push(base('e' + everything.length, { ...(temporary ? { temporary } : {}), ...(terminal ? { terminal } : {}), ...(sync ? { sync } : {}) }));
for (const previous of ['old', undefined, 'dev', 'nope']) verdictCases('all kinds prev=' + previous, everything, 'dev', 'Dev', previous);
verdictCases('empty', [], 'dev', 'Dev', 'old');
verdictCases('one stamp', [base('a')], 'dev', 'Dev', undefined);
verdictCases('one skip', [base('a', { sync: sy('dev', 'Dev') })], 'dev', 'Dev', undefined);
for (let i = 0; i < Number(count); i++) {
  const owners = ['dev', 'old', 'other', undefined];
  const sessions = Array.from({ length: next() % 12 }, (_, k) => base('r' + k, {
    ...(next() % 5 === 0 ? { temporary: true } : {}), ...(next() % 6 === 0 ? { terminal: true } : {}),
    ...(next() % 4 ? { sync: sy(pick(owners), pick(['Dev', 'Old', 'X', undefined])) } : {}),
  }));
  verdictCases('random stamp/' + i, sessions, 'dev', 'Dev', pick(['old', undefined, 'other']));
}

// Fixed boundaries (counted apart from the cases above).
const before = cases.length;
homeCase('fixed no projects', [], '/a');
homeCase('fixed one inside', [proj('a', '/a')], '/a/b');
homeCase('fixed one outside', [proj('a', '/x')], '/a/b');
homeCase('fixed equal lengths both inside', [proj('a', '/a'), proj('b', '/a')], '/a/b');
homeCase('fixed deepest last', [proj('a', '/a'), proj('b', '/a/b'), proj('c', '/a/b/c')], '/a/b/c');
verdictCases('fixed empty', [], 'dev', 'Dev', undefined);
for (const temporary of [false, true]) for (const terminal of [false, true])
  for (const sync of [undefined, sy('dev', 'Dev'), sy('dev', 'Old'), sy('old', 'Old'), sy('other', 'Other')])
    verdictCases('fixed arm', [base('a', { temporary, terminal, ...(sync ? { sync } : {}) })], 'dev', 'Dev', 'old');
verdictCases('fixed owner-less sync, no previous', [base('a', { sync: {} })], 'dev', 'Dev', undefined);
const fixed = cases.length - before;

if (!runner) {
  console.log(cases.length + ' fixtures (' + fixed + ' fixed)');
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
    const actual = fields[lane === 'hand' ? 0 : 1];
    if (actual !== fixture.expected && differences++ < 12)
      console.error(i, fixture.label, actual.slice(0, 80), 'expected', fixture.expected.slice(0, 80));
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
