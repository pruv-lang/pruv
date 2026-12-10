// LMAP-TT output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>\t<aux>` line per case.
// run.py's lair copy holds Lair dc75b4738 src/backend/path-compare.ts and project-relocate/map.ts as written (`.ts` added
// to relative imports), plus scope_ts.ts / spec_scope.ts: the exact source blocks of project-relocate/scope.ts
// (validateRelocateTarget, countWithin, worktreeInside, liveWorktree, relocateScope, checkRelocateInside) after a preamble
// standing in for the imports (WireError / wire, projectFolder, canonicalPath, validateProjectFolders, directoryExists).
// spec_scope.ts is the same block with the spec withinPath of README.md KD-1 (both sides absolute). The judge runs as
// linux with cwd '/'. Texts (ids and aux too) are `x` + UTF-8 hex, lists comma-joined or `_`.
//   V  validateRelocateTarget -> L / S / O / N (the WireError key) or `-`; aux = the host's resolve(path)
//   C  countWithin            -> the count
//   S  relocateScope          -> <ids>|<rewritten>|<delegations>|<inside worktree ids>|<git root worktree ids>
//   I  checkRelocateInside    -> <canonicalPath arguments>|<validateProjectFolders mapped list>
import { pathToFileURL } from 'node:url';
import { join, posix } from 'node:path';
import { readFileSync } from 'node:fs';

Object.defineProperty(process, 'platform', { value: 'linux', configurable: true });
process.chdir('/');
const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('scope_ts.ts');
const spec = await load('spec_scope.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const KEYS = { 'wireWork.relocate.linked': 'L', 'wireWork.relocate.same': 'S', 'wireWork.relocate.otherProject': 'O', 'wireWork.relocate.nested': 'N' };

function runCase(m, c) {
  if (c.k === 'V') {
    const given = posix.resolve(c.path);
    m.setHook({ canonical: p => (p === given ? c.real : c.canonical) });
    try {
      m.validateRelocateTarget({ projectId: c.projectId, from: c.from, path: c.path, trust: true, broad: false },
        { workspaceRoot: null, dataDirectory: '/d', projects: c.projects });
      return ['-', given];
    } catch (e) {
      if (!(e instanceof m.WireError)) throw e;
      return [KEYS[e.key], given];
    }
  }
  if (c.k === 'C') return [String(m.countWithin(c.from, c.paths.map(p => (p === '' ? undefined : p)))), ''];
  if (c.k === 'S') {
    const sessions = new Map(c.sessions.map(s => [s.id, { id: s.id, projectId: s.projectId, projectPath: s.projectPath,
      worktreeId: s.worktreeId ?? undefined, delegations: s.delegations }]));
    const worktrees = c.worktrees.map(w => ({ id: w.id, sourceRoot: w.sourceRoot, dir: w.dir, prepRoot: w.prepRoot ?? undefined,
      managedDir: w.managedDir ?? undefined, stage: w.removed ? 'removed' : 'ready', kind: w.kind }));
    const none = () => [];
    const deps = { sessions, sessionFolders: none, worktrees: () => worktrees, schedules: none, sources: none, browserKeys: none,
      checkpointKeys: none, ruleTargetKeys: none, githubPrFolders: none };
    const r = m.relocateScope(deps, { id: c.projectId, path: c.from, folders: [] }, c.to);
    const wid = list => lst(list.map(w => hx(w.id)));
    const gitIds = r.gitRoots.map(root => worktrees.find(w => w.kind === 'worktree' && w.stage !== 'removed' && w.sourceRoot === root).id);
    return [[lst(r.sessionIds.map(hx)), r.counts.sessions, r.counts.delegations, wid(r.worktrees), lst(gitIds.map(hx))].join('|'), ''];
  }
  if (c.k === 'I') {
    const sessions = new Map(c.sessions.map(s => [s.id, { id: s.id, projectPath: s.projectPath }]));
    const seenArgs = [];
    let mapped = [];
    m.setHook({ canonical: p => { seenArgs.push(p); return p; }, folders: (to, list) => { mapped = list; } });
    m.checkRelocateInside({ sessions, sources: () => c.sources },
      { id: c.projectId, path: c.from, folders: c.stored.map(path => ({ path })) },
      { from: c.from, to: c.to, sessionIds: c.sessionIds }, { dataDirectory: '/d' });
    return [lst(seenArgs.map(hx)) + '|' + lst(mapped.map(hx)), ''];
  }
  throw new Error('kind ' + c.k);
}

const out = [];
for (const c of cases) {
  const [a, aux] = runCase(ts, c);
  const [b] = runCase(spec, c);
  out.push([a, b, a === b ? '' : (c.rel ? 'KD-1' : 'UNEXPLAINED'), hx(aux)].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
