// LMAP-TU output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>\t<aux>` line per case.
// run.py's lair copy holds Lair 813f560de src/backend/path-compare.ts and project-relocate/map.ts as written (`.ts` added to
// relative imports), plus blocks_ts.ts / blocks_spec.ts (the exact source blocks of project-relocate/scope.ts: BUSY_STAGES,
// liveWorktree, relocateBlocks, unmanagedWorktrees, gitTopLevel, planIdOf) and job_ts.ts / job_spec.ts (the blocks of
// project-relocate/job.ts: JOB_STAGES, object, text, readShape, recoveryAction, renameRecoveryAction, rollbackArchives), each
// after a preamble standing in for the imports. The spec files differ from the TS ones only by the KDs of README.md:
//   KD-1 withinPath demands both sides absolute; KD-2 the unmanaged sort is byte order, not ICU localeCompare;
//   KD-3 gitTopLevel trims ASCII whitespace only; KD-4 planIdOf's text is '' when a text is over 1 MiB (judged in here).
// The judge runs as linux with cwd '/'. Texts are `x` + UTF-8 hex, lists comma-joined or `_`.
//   B  relocateBlocks    -> code:<ids>:<path or ->;...      aux = the PR check folders (hex list) in the order the host is asked
//   U  unmanagedWorktrees -> F:<root>|<path>,...;U:<root>,... (hex)
//   T  gitTopLevel       -> hex or `-`
//   J  planIdOf text     -> hex of the text
//   R  readShape         -> the stage or `-`
//   A  recoveryAction    -> finished / rollback
//   N  renameRecoveryAction -> finished / rollback / rollback-rename / locate / keep
//   S  rollbackArchives (one move) -> skip / occupied / rename
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

Object.defineProperty(process, 'platform', { value: 'linux', configurable: true });
process.chdir('/');
const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('blocks_ts.ts');
const spec = await load('blocks_spec.ts');
const jts = await load('job_ts.ts');
const jspec = await load('job_spec.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const STAGE = { creating: 'creating', preparing: 'preparing', merging: 'merging', ready: 'ready', removed: 'removed' };

function blocks(m, c) {
  const pathsAsked = [];
  const set = xs => ({ has: x => xs.includes(x) });
  const sessions = new Map(c.sessions.map(s => [s.id, { id: s.id, projectPath: s.projectPath }]));
  const busyOf = new Map(c.sessions.filter(s => s.busy).map(s => [s.id, s.busy]));
  const records = c.worktrees.map(w => ({ dir: w.dir, sourceRoot: w.sourceRoot, stage: w.stage, kind: w.kind, sessionIds: w.sessionIds }));
  const deps = {
    sessions, busyOf, worktrees: () => records, workspacePath: () => (c.noWorkspace ? null : '/ws'), restartRequired: () => c.restart,
    active: set(c.sessions.filter(s => s.running).map(s => s.id)), preparing: set([]), sendPreparing: set([]), restarting: set([]), planning: set([]),
    adminHeld: p => c.held.includes(p), precheckRunning: p => c.precheck.includes(p),
    creatingPrWithin: p => { pathsAsked.push(p); return c.prCreating.includes(p); },
    foreignOwner: s => c.sessions.find(x => x.id === s.id).foreign, coeditBusyWithin: () => c.coedit,
    githubReadingWithin: p => c.github.includes(p), sourceReading: () => c.sourceRead,
  };
  const scope = { projectId: 'P1', from: c.from, to: c.to, oldExists: c.oldExists, sessionIds: c.scopeSessions,
    worktrees: records.filter((_, i) => c.worktrees[i].inside), gitRoots: c.gitRoots };
  const out = m.relocateBlocks(deps, scope, c.gitTops, c.rename ? 'rename' : 'relocate');
  return [out.map(b => `${b.code}:${b.sessionIds ? b.sessionIds.map(hx).join(',') : '_'}:${b.path === undefined ? '-' : hx(b.path)}`).join(';'),
    pathsAsked.map(hx).join(',')];
}

async function unmanaged(m, c) {
  const runGit = async (cwd, _a) => {
    const i = c.roots.indexOf(cwd);
    const o = c.outs[i];
    if (!o.ok) { if (o.how === 'throw') throw new Error('git'); return { code: 1, out: o.out }; }
    return { code: 0, out: o.out };
  };
  const r = await m.unmanagedWorktrees(c.roots, c.known, runGit);
  return `F:${lst(r.found.map(f => hx(f.root) + '|' + hx(f.path)))};U:${lst(r.unknown.map(hx))}`;
}

async function topLevel(m, c) {
  const top = await m.gitTopLevel(async () => { if (!c.ok && c.how === 'throw') throw new Error('git'); return { code: c.ok ? 0 : 1, out: c.out }; }, '/x');
  return top === undefined ? '-' : hx(top);
}

function planText(m, c) {
  const plan = { from: c.from, to: c.to, sessionIds: c.ids, counts: c.counts, unmanagedWorktrees: c.found, unmanagedUnknown: c.unknown,
    ...(c.rename ? { rename: c.rename } : {}) };
  return hx(m.planIdOf(plan));
}

function readShape(m, c) {
  const r = m.readShape(JSON.parse(c.raw));
  return r === undefined ? '-' : r.stage;
}

async function runCase(m, jm, c, isSpec) {
  switch (c.k) {
    case 'B': { const [a, aux] = blocks(m, c); return [a, aux]; }
    case 'U': return [await unmanaged(m, c), ''];
    case 'T': return [await topLevel(m, c), ''];
    case 'J': {
      const big = c.big === true;
      return [isSpec && big ? hx('') : planText(m, c), ''];
    }
    case 'R': return [readShape(jm, c), ''];
    case 'A': return [jm.recoveryAction({ to: c.to }, c.db ?? undefined), ''];
    case 'N': return [jm.renameRecoveryAction({ to: c.to, stage: c.stage }, c.db ?? undefined, { fromExists: c.fromExists, toExists: c.toExists }), ''];
    case 'S': {
      const have = new Set([...(c.toExists ? ['/t'] : []), ...(c.fromExists ? ['/f'] : [])]);
      jm.setFs(p => have.has(p));
      const failures = jm.rollbackArchives({ archives: [{ from: '/f', to: '/t', done: c.done }] });
      const renamed = jm.takeRenames();
      return [failures.length ? 'occupied' : renamed.length ? 'rename' : 'skip', ''];
    }
    default: throw new Error('kind ' + c.k);
  }
}

const out = [];
for (const c of cases) {
  const [a, aux] = await runCase(ts, jts, c, false);
  const [b] = await runCase(spec, jspec, c, true);
  let row = '';
  if (a !== b) row = c.rel ? 'KD-1' : c.kd2 ? 'KD-2' : c.kd3 ? 'KD-3' : c.big ? 'KD-4' : 'UNEXPLAINED';
  out.push([a, b, row, aux].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
