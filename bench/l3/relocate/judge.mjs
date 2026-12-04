// LMAP-ED output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds relocation.ts: lines 9-168 of Lair 38275d93 src/backend/session-relocation.ts (RelocationBusy
// through commitMove, checked against a pinned sha256), after a preamble standing in for the imports (types as `any`,
// randomUUID, wire / WireError, policyProject, wireReason, sessionFolderProblem, validateWorkspace, within; the case
// tables arrive through globalThis.__case), followed by `export { planMove, commitMove, folderLocked }` and an
// `undoRefused` function whose body is the exact undoOf condition of line 133. spec_relocation.ts is the same text: no
// KD row edits the spec (README.md "Intent / bug / accident"), so ts and spec must agree on every case.
//
// A case prints `<rel>|<busy>|<code>|<nf>|<pa>|<keep>|<after>|<disp>|<undo>`:
//   rel   = sessionRelocatable 0/1;  busy = sessionBusyReason 0 none / 1 terminal / 2 delegation / 3 apply / 4 restore;
//   code  = planMove 0 ok, else the WireError key in TS order (validateWorkspace throw 7, checkedProject throw 12);
//   nf / keep / after = on success, commitMove's saved noFolder (0/1), the index of the first old relocation kept, and
//           the afterTurnId index (-1 none); `-` on a refusal. saveHead must get the same session the live object ends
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
  'wireDoor.relocate.busyTerminal': 1, 'wireDoor.relocate.busyDelegation': 2, 'wireDoor.relocate.busyApply': 3,
  'wireDoor.relocate.busyRestore': 4, 'wireDoor.relocate.worktree': 5, 'wireWork.request.projectPathRequired': 6,
  'wireDoor.relocate.same': 8, 'wireDoor.relocate.changed': 9, 'wireDoor.relocate.undoMismatch': 10,
  'wireDoor.relocate.outside': 11, 'wireDoor.relocate.noProject': 13,
};
const BUSY = { terminal: 1, delegation: 2, apply: 3, restore: 4 };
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
  const busy = BUSY[m.sessionBusyReason(d, s.id)] ?? 0;
  const pa0 = m.projectAfterMove(s, c.calc.target, c.request.projectId, d.projects());
  const pa = pa0 === undefined ? '~' : hx(pa0);
  const disp = m.dispatchedTurn(s, c.turnQuery) ? 1 : 0;
  const undo = c.request.undoOf === undefined ? '-' : m.undoRefused(d, s, c.request, c.calc.target, c.calc.noFolder) ? 0 : 1;
  let code = 0, plan;
  try {
    plan = m.planMove(d, s, c.request);
  } catch (e) {
    if (e instanceof m.WireError) code = KEY[e.key] ?? `KEY:${e.key}`;
    else if (e?.message === 'invalid workspace') code = 7;
    else if (e?.checked) code = 12;
    else throw e;
  }
  let nf = '-', keep = '-', after = '-';
  if (code === 0) {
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
    after = record.afterTurnId === undefined ? -1 : turns.length && record.afterTurnId === turns.at(-1).id ? turns.length - 1 : 'AFTER';
    if ((turns.length === 0) !== (record.afterTurnId === undefined)) return 'AFTER';
  }
  return [rel, busy, code, nf, pa, keep, after, disp, undo].join('|');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}\t-`).join('\n') + '\n');
