import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact ec8f9b03 source lines of src/backend/sync-owner.ts (escapes keep the Korean text).
const excerpts = [
  ["src/backend/sync-owner.ts", 19, [
    "export function transferSyncOwner(deps: SyncOwnerDeps, current: Session, target: string, deviceId: string, deviceName: string): void {",
    "  const next = { ...current };",
    "  next.projectPath = target;",
    "  // \uc9c0\uae08 \ubcf4\uc774\ub294 \uc18c\uc18d\uc740 \uc0c8 \uacbd\ub85c\ub97c \ub2f4\ub294 \uac00\uc7a5 \uae4a\uc740 \ub4f1\ub85d \ud504\ub85c\uc81d\ud2b8\ub85c \ub2e4\uc2dc \uacc4\uc0b0\ud55c\ub2e4(\ud615\uc2dd 15 \uc774\ud6c4\ub294 \uce78\uc774 \uc18c\uc18d\uc774\ub2e4).",
    "  const home = [...deps.projects()].filter(project => within(project.path, target)).sort((a, b) => b.path.length - a.path.length)[0];",
    "  if (home) next.projectId = home.id; else delete next.projectId;",
    "  delete next.worktreeId; delete next.isolation; delete next.chatFolder; delete next.noFolder;",
    "  delete next.engineThreads;",
    "  next.sync = { ...current.sync, owner: deviceId, ownerName: deviceName, originProjectPath: target };",
    "  if (home) next.sync.originProjectName = home.name; else delete next.sync.originProjectName;",
    "  deps.saveHead(next);",
    "  current.projectPath = next.projectPath;",
    "  if (next.projectId) current.projectId = next.projectId; else delete current.projectId;",
    "  delete current.worktreeId; delete current.isolation; delete current.chatFolder; delete current.engineThreads; delete current.noFolder;",
    "  current.sync = next.sync;",
    "  deps.forgetPlan(current.id);",
    "  deps.changed();",
    "}",
  ]],
  ["src/backend/sync-owner.ts", 48, [
    "export function stampSyncOwners(deps: StampOwnersDeps, deviceId: string, deviceName: string, previous?: string): void {",
    "  for (const session of deps.sessions()) {",
    "    if (session.temporary || session.terminal) continue;",
    "    const own = session.sync;",
    "    if (own && own.owner !== deviceId && own.owner !== previous) continue;",
    "    if (own && own.owner === deviceId && own.ownerName === deviceName) continue;",
    "    const next = { ...session };",
    "    next.sync = { ...(own ?? {}), owner: deviceId, ownerName: deviceName };",
    "    deps.saveHead(next);",
    "    session.sync = next.sync;",
    "  }",
    "}",
  ]],
];

const sourceLines = readFileSync(joinPath(lair, 'src/backend/sync-owner.ts'), 'utf8').split(/\r?\n/);
const pieces = new Map(excerpts.map(([file, first, lines]) => {
  lines.forEach((line, i) => assert.equal(sourceLines[first - 1 + i], line, file + ':' + (first + i)));
  return [first, lines.join('\n')];
}));
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

// `within` is a host fact: the project path is the target or a parent directory of it.
const within = (root, target) => target === root || target.startsWith(root.endsWith('/') ? root : root + '/');
const code = [19, 48].map(first => pieces.get(first)).join('\n').replace(/^export /gm, '');
const L = new Function('within', strip(code) + '\nreturn { transferSyncOwner, stampSyncOwners };')(within);

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const row = (...values) => values.join('\t');
const flag = x => x ? 1 : 0;
const csv = list => list.length ? list.join(',') : '-';
const uncsv = field => field === '' ? [] : field.split(',').map(Number);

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
  add(label, row('H', csv(projects.map(p => p.path.length)), csv(projects.map(p => flag(within(p.path, target))))), index, Number);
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

// stampSyncOwners: one session verdict is stamped (saveHead called) or skipped.
function stampSessions(label, sessions, deviceId, deviceName, previous) {
  const saved = [];
  const flags = sessions.map(s => ({
    temporary: flag(s.temporary), terminal: flag(s.terminal), has: flag(s.sync), dev: flag(s.sync && s.sync.owner === deviceId),
    prev: flag(s.sync && s.sync.owner === previous), same: flag(s.sync && s.sync.ownerName === deviceName),
  }));
  L.stampSyncOwners({ sessions: () => sessions, saveHead: s => saved.push(s) }, deviceId, deviceName, previous);
  const stamped = sessions.map(s => flag(saved.some(x => x.id === s.id)));
  for (const s of saved) { assert.equal(s.sync.owner, deviceId, label); assert.equal(s.sync.ownerName, deviceName, label); }
  return { flags, stamped };
}
const sessionRow = (kind, f) => row(kind, ...['temporary', 'terminal', 'has', 'dev', 'prev', 'same'].map(k => csv(f.map(x => x[k]))));
function verdictCases(label, sessions, deviceId, deviceName, previous) {
  const copy = sessions.map(s => ({ ...s, ...(s.sync ? { sync: { ...s.sync } } : {}) }));
  const { flags, stamped } = stampSessions(label, copy, deviceId, deviceName, previous);
  add(label + ' batch', sessionRow('B', flags), stamped, uncsv);
  flags.forEach((f, i) => add(label + ' one/' + i, row('S', f.temporary, f.terminal, f.has, f.dev, f.prev, f.same), stamped[i], Number));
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
