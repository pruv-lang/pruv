// LMAP-DD output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds pr.ts: stubs for the imports participantProblem reaches (posix `path`, `WireError` / `wire`
// returning the key, `engineInstallOnlyJob` reading the case's installing flag, `installingError`, `withJosa`,
// `ENGINE_LABELS`), the copied lines of src/shared/contracts.ts (ENGINE_IDS l472, l1734, l1736-1737) and the exact source
// lines of ParticipantHome, ID_PATTERN, participantProfile, homesRoot, checkedId, participantHomePath, insideHomes,
// ParticipantProblemDeps and participantProblem of src/backend/participant-run.ts at 0db0d8f2 (asserted line by line),
// plus one export line. Node strips the types and runs them as written.
// The spec column is the TS column except where README.md lists a known difference:
//   KD-1 a data dir that is not a normalized absolute path (trailing '/', '//', '.' / '..' segments, relative, '') is
//        joined by concatenation in the port (the host passes path.resolve'd dirs; posix join would normalize it).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const R = await import(pathToFileURL(join(lair, 'pr.ts')).href);

const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');
const PARTS = ['root', 'home', 'tmp', 'claude', 'codex'];
const SUFFIX = ['', '/home', '/tmp', '/claude', '/codex'];
const CODES = {
  'wireRequests.participant.engineUnsupported': 1, 'wireRequests.participant.policyOff': 2,
  'wireRequests.participant.policyEngine': 3, 'wireRequests.participant.boundaryChecking': 4,
  'wireRemote.participant.noBoundary': 6, 'wireRequests.participant.noPermission': 8,
  'wireRequests.participant.cleaning': 9, 'wireRequests.participant.needsKey': 10,
  'wireRequests.participant.engineMissing': 12,
};
const I18N = { key: 'boundary.reasonI18n' };     // the reasonI18n marker object of an unavailable boundary

// a normalized absolute posix dir: '/' or '/seg(/seg)*' with no empty, '.' or '..' segment
const normalized = d => d === '/' || (d.startsWith('/') && d.slice(1).split('/').every(s => s !== '' && s !== '.' && s !== '..'));
const concatRoot = d => (d === '/' ? '' : d) + '/participant-homes';

const problem = c => {
  R.setInstalling(c.installing);
  const deps = {
    limits: { allowed: c.allowed, engines: c.policy.map(k => R.ENGINE_IDS[k]) },
    boundary: c.boundary === 0 ? undefined : c.boundary === 1 ? { available: true, kind: 'seatbelt' }
      : { available: false, ...(c.reason === null ? {} : { reason: c.reason }), ...(c.i18n ? { reasonI18n: I18N } : {}) },
    grant: c.grant ? { projectIds: c.projects, keys: { ...(c.keyA ? { anthropic: 'sk-a' } : {}), ...(c.keyO ? { openai: 'sk-o' } : {}) } } : undefined,
    hasProject: () => c.hasProject,
    cleaning: () => c.cleaning,
    engineState: c.missing ? 'missing' : 'ready',
  };
  const e = R.participantProblem(R.ENGINE_IDS[c.engine], c.pid === null ? undefined : c.pid, deps);
  if (e === undefined) return 0;
  if (e instanceof R.WireError) {
    if (e.key === 'installing') return 11;
    if (e.key === I18N) return 5;
    if (CODES[e.key] === undefined) throw new Error('unknown key ' + e.key);
    return CODES[e.key];
  }
  if (e.message !== c.reason) throw new Error('plain error with another text');
  return 7;
};

const home = (d, person, project, part) => {
  try {
    return hex(R.participantHomePath(d, person, project)[PARTS[part]]);
  } catch (e) {
    if (!(e instanceof R.WireError)) throw e;
    return e.key === 'wireWork.participant.personIdInvalid' ? 'E1' : e.key === 'wireWork.participant.projectIdInvalid' ? 'E2' : 'E?';
  }
};
const specHome = (d, person, project, part) => {
  if (!R.ID_PATTERN.test(person)) return 'E1';
  if (!R.ID_PATTERN.test(project)) return 'E2';
  return hex(`${concatRoot(d)}/${person}/${project}${SUFFIX[part] ?? ''}`);
};
const pathAll = (f, d, person, project) => {
  const r = [0, 1, 2, 3, 4].map(k => f(d, person, project, k));
  return r[0].startsWith('E') ? r[0] : r.join(' ');
};

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) {
  let ts, spec;
  if (c.p === 'P') {
    ts = spec = String(problem(c));
  } else if (c.p === 'C') {
    ts = spec = R.ID_PATTERN.test(c.v) ? '1' : '0';
  } else if (c.p === 'H') {
    ts = home(c.d, c.person, c.project, c.part);     // part 0..4 only (a port code, the TS record field)
    spec = normalized(c.d) ? ts : specHome(c.d, c.person, c.project, c.part);
  } else if (c.p === 'S') {
    ts = pathAll(home, c.d, c.person, c.project);
    spec = normalized(c.d) ? ts : pathAll(specHome, c.d, c.person, c.project);
  } else if (c.p === 'I') {
    ts = R.insideHomes(c.d, c.t) ? '1' : '0';
    const root = concatRoot(c.d) + '/';
    spec = normalized(c.d) ? ts : (c.t.startsWith(root) && c.t !== root ? '1' : '0');
  } else if (c.p === 'F') {
    ts = spec = hex(R.participantProfile());
  } else {
    throw new Error('bad case ' + c.p);
  }
  lines.push(`${ts}|${spec}`);
}
process.stdout.write(lines.join('\n') + '\n');
