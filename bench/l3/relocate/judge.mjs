// LMAP-ABS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds relocation.ts: the pinned range of src/backend/session-relocation.ts (checked by line number
// and sha256), after a preamble standing in for the imports (types as `any`, randomUUID, wire / WireError,
// policyProject, wireReason, sessionFolderProblem, validateWorkspace, within; the case tables arrive through
// globalThis.__case), followed by `export { planMove, commitMove, folderLocked }` and an `undoRefused` function whose
// condition run.py cuts out of the undoOf line. spec_relocation.ts is the same text: no KD row edits the spec
// (README.md "Intent / bug / accident"), so ts and spec must agree on every case.
//
// A case prints `<rel>|<busy>|<plan>|<nf>|<pa>|<keep>|<after>|<disp>|<undo>`:
//   rel   = sessionRelocatable 0/1;  busy = sessionBusyReason as a Busy name, `-` for none;
//   plan  = planMove: `Ok`, else the Refusal name of the WireError key (a validateWorkspace throw is TargetInvalid, a
//           checkedProject throw is Checked);
//   nf / keep / after = on success, commitMove's saved noFolder (0/1), the index of the first old relocation kept, and
//           the afterTurnId index (`-` none); `-` on a refusal. saveHead must get the same session the live object ends
//           as (else SAVED), changed() must run once (CHANGED), plan.target must be run.py's target (TARGET), the saved
//           projectId must be projectAfterMove's (PID);
//   pa    = projectAfterMove(session, target, request.projectId, projects) hex, `~` for undefined;
//   disp  = dispatchedTurn(session, turnQuery) 0/1;  undo = !undoRefused 0/1, `-` when the request has no undoOf.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('relocation.ts');
const spec = await load('spec_relocation.ts');

const KEY = {
  'wireDoor.relocate.busyTerminal': 'Busy(Terminal)', 'wireDoor.relocate.busyDelegation': 'Busy(Delegation)',
  'wireDoor.relocate.busyApply': 'Busy(Apply)', 'wireDoor.relocate.busyRestore': 'Busy(Restore)',
  'wireDoor.relocate.worktree': 'Worktree', 'wireWork.request.projectPathRequired': 'PathRequired',
  'wireDoor.relocate.same': 'Same', 'wireDoor.relocate.changed': 'Changed',
  'wireDoor.relocate.undoMismatch': 'UndoMismatch', 'wireDoor.relocate.outside': 'Outside',
  'wireDoor.relocate.noProject': 'NoProject',
};
const BUSY = { terminal: 'Terminal', delegation: 'Delegation', apply: 'Apply', restore: 'Restore' };
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');

function session(c) {
  const s = { id: c.session.id, projectPath: c.session.projectPath, turns: c.turns.map(t => ({ ...t })) };
  for (const k of ['noFolder', 'worktreeId', 'projectId', 'terminal', 'delegations', 'relocations']) {
    if (k in c.session) s[k] = structuredClone(c.session[k]);
  }
  return s;
}

function deps(c, s, out) {
  const checkedProject = p => {
    const k = c.checked[p] ?? 0;
    if (k === 1) throw Object.assign(new Error('folder problem'), { folderProblem: true, checked: true });
    if (k === 2) throw Object.assign(new Error('other error'), { checked: true });
    return p;
  };
  return {
    workspacePath: () => c.workspace, restartRequired: () => c.restart,
    active: { has: () => c.active, get: () => undefined }, preparing: { has: () => c.preparing },
    checkedProject,
    noFolder: { path: () => c.noFolderPath, is: p => c.noFolderPaths.includes(p) },
    projects: () => new Map(c.projects.map(id => [id, { id }])),
    sessions: new Map(c.present ? [[s.id, s]] : []),
    delegationRuns: new Map(c.runs.map((sid, i) => [`r${i}`, { sessionId: sid }])),
    mainApplying: { has: () => c.mainApplying }, writeLocks: { has: id => c.writeLocks.includes(id) },
    writeHolds: new Map(c.holds.map((h, i) => [`h${i}`, h])),
    saveHead: next => { out.saved.push(next); }, changed: () => { out.changes += 1; },
    snapshot: () => ({}), notifyFailed: () => {},
  };
}

function run(m, c) {
  globalThis.__case = c;
  const s = session(c);
  const out = { saved: [], changes: 0 };
  const d = deps(c, s, out);
  const rel = m.sessionRelocatable(d, s) ? 1 : 0;
  const why = m.sessionBusyReason(d, s.id);
  const busy = why === undefined ? '-' : BUSY[why] ?? `BUSY:${why}`;
  const pa0 = m.projectAfterMove(s, c.calc.target, c.request.projectId, d.projects());
  const pa = pa0 === undefined ? '~' : hx(pa0);
  const disp = m.dispatchedTurn(s, c.turnQuery) ? 1 : 0;
  const undo = c.request.undoOf === undefined ? '-' : m.undoRefused(d, s, c.request, c.calc.target, c.calc.noFolder) ? 0 : 1;
  let code = 'Ok', plan;
  try {
    plan = m.planMove(d, s, c.request);
  } catch (e) {
    if (e instanceof m.WireError) code = KEY[e.key] ?? `KEY:${e.key}`;
    else if (e?.message === 'invalid workspace') code = 'TargetInvalid';
    else if (e?.checked) code = 'Checked';
    else throw e;
  }
  let nf = '-', keep = '-', after = '-';
  if (code === 'Ok') {
    if (plan.target !== c.calc.target) return 'TARGET';
    const old = s.relocations ?? [];
    const turns = s.turns;
    const { record } = m.commitMove(d, s, plan);
    if (out.changes !== 1 || out.saved.length !== 1) return 'CHANGED';
    const next = out.saved[0];
    if (next.projectPath !== s.projectPath || next.relocations !== s.relocations || next.noFolder !== s.noFolder
        || next.projectId !== s.projectId || ('projectId' in next) !== ('projectId' in s)) return 'SAVED';
    if (('projectId' in next ? hx(next.projectId) : '~') !== hx(plan.projectIdAfter ?? '') && !(plan.projectIdAfter === undefined && !('projectId' in next))) return 'PID';
    if (('projectId' in next ? hx(next.projectId) : '~') !== pa) return 'PID';
    nf = next.noFolder === true ? 1 : 'noFolder' in next ? 'NF' : 0;
    const rs = next.relocations;
    keep = old.length + 1 - rs.length;
    if (rs.at(-1) !== record || rs.slice(0, -1).some((r, i) => r !== old[keep + i])) return 'RELOC';
    after = record.afterTurnId === undefined ? '-' : turns.length && record.afterTurnId === turns.at(-1).id ? turns.length - 1 : 'AFTER';
    if ((turns.length === 0) !== (record.afterTurnId === undefined)) return 'AFTER';
  }
  return [rel, busy, code, nf, pa, keep, after, disp, undo].join('|');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}\t-`).join('\n') + '\n');
