// LMAP-ET output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (a stub header for what the port does not take, then the exact source lines at 5ee126a9,
// asserted piece by piece: project-relocate/rename.ts 11-73, requests/projects.ts 10-134) and spec.ts (lair.ts with
// README KD-1 / KD-2 / KD-3). Node strips the types and runs the lines as written.
// The stub header stands in for the sibling modules (README "Host"): lstatSync / canonicalPath / broadKind /
// realFolderName read the case's world, inside / within are `b === a || b starts with a + '/'`, samePath is ===.
// Encodings (harness.rs prints the same):
//   R -> refusal code, or `0:<hex of the returned name>`; T -> refusal code or 0; P -> hex of projectName;
//   O -> project index, P + history index, or -1; A -> a (alreadyRegistered) / l (projectLimit) / r (registered);
//   E -> existing index / l / r; D -> `nf`, or `<flags per session>|<people hex in cleanParticipantHomes order>`
//        (flag 1 member, 2 unlinked, 4 stopped).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const CODE = { nameEmpty: 1, nameDot: 2, nameSeparator: 3, nameControl: 4, nameForbidden: 5, nameTrailing: 6,
  nameTooLong: 7, nameReserved: 8, same: 9, caseOnly: 10, notDirectory: 11, appFolder: 12, containsProject: 13,
  otherProject: 14, exists: 15, broad: 16 };
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const list = v => v.length ? v.join(',') : '_';

function refusal(m, f) {
  try { return f(); } catch (e) {
    if (!(e instanceof m.WireError)) throw e;
    const key = e.w.key;
    if (key.startsWith('wireWork.rename.')) return String(CODE[key.slice(16)] ?? 99);
    if (key === 'wireRequests.projects.alreadyRegistered') return 'a';
    if (key === 'wireRequests.service.projectLimit') return 'l';
    if (key === 'wireRequests.skills.projectNotFound') return 'nf';
    return 'E:' + key;
  }
}

function deps(c, log) {
  const projects = new Map((c.projects ?? []).map((p, i) => [p.id ?? `p${i}`, { id: p.id ?? `p${i}`, path: p.path }]));
  return {
    projects, sessions: new Map((c.sessions ?? []).map((s, i) => [`s${i}`, s])), maxProjects: c.max ?? 100,
    projectName: p => p, projectFolder: p => p, relinkedTo: () => [], commitWorktree: () => {}, saveProject: () => {},
    removeProject: (_id, unlinked) => { log.unlinked = unlinked.map(s => s.id); }, readProjectSources: () => [],
    dropSourceFiles: async () => {}, activeRun: id => (c.active ?? []).includes(id) ? { done: Promise.resolve(), attemptId: 'x' } : undefined,
    stop: id => { log.stopped.push(id); }, dataDirectory: () => '/data', participantHomePeople: () => c.home ?? [],
    cleanParticipantHomes: targets => { log.people = targets.map(t => t.personId); }, rescope: () => {},
    forgetBrowser: () => {}, reevaluateParticipantRuns: () => {}, changed: () => {}, snapshot: () => ({}),
  };
}

function one(m, c0) {
  const c = structuredClone(c0);
  switch (c.p) {
    case 'R': {
      m.setWorld({ reserved: c.reserved });
      return refusal(m, () => `0:${hex(m.validateRenameName(c.input, c.current))}`);
    }
    case 'T': {
      m.setWorld(c.world);
      return refusal(m, () => { m.planRenameTarget({ workspaceRoot: c.ws, dataDirectory: c.data, projects: c.projects },
        { id: c.id, path: c.from }, c.name); return '0'; });
    }
    case 'P': return hex(m.projectName(c.path));
    case 'O': {
      const r = m.outsideProjectOf(c.ws, c.projects, () => c.history, c.path);
      if (r === undefined) return '-1';
      return String(r.id !== undefined ? c.projects.indexOf(r) : c.projects.length + c.history.indexOf(r.path));
    }
    case 'A': {
      const log = { stopped: [] };
      return refusal(m, () => { m.addProject(deps(c, log), { kind: 'add-project', path: c.path }); return 'r'; });
    }
    case 'E': {
      const log = { stopped: [] };
      const d = deps(c, log);
      const order = [...d.projects.values()];
      return refusal(m, () => { const r = m.ensureProject(d, c.path, false); return r.created ? 'r' : String(order.indexOf(r.project)); });
    }
    case 'D': {
      const log = { stopped: [], people: [], unlinked: [] };
      const d = deps(c, log);
      const had = [...d.sessions.values()].map(s => Object.hasOwn(s, 'projectId'));
      const r = refusal(m, () => { m.removeProjectRecord(d, c.projectId); return null; });
      if (r !== null) return r;
      const flags = [...d.sessions.values()].map((s, i) => (had[i] && !Object.hasOwn(s, 'projectId') ? 1 : 0)
        + (log.unlinked.includes(s.id) ? 2 : 0) + (log.stopped.includes(s.id) ? 4 : 0));
      return `${list(flags)}|${list(log.people.map(hex))}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));
