// LMAP-DM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/browser-target.ts at 2b94c19e (LMAP-O form: run.py checks every cut piece is
// a run of lines of the copy) with the types stripped. The imports are host stubs: `isNeutralFolder` answers false (the
// host checks it before calling the port), `withinPath` answers the case's host flags in call order (the loops call it
// in entry order, after the cheaper tests of the views loop short-circuit).
// Per case it prints `<answer>\t<harness line>`. Answers: S `T` / `F`; X the bit word (1 remote, 2 sentFrom, 4 port)
// read off the keys of the returned object; W / D the index the returned key names, -1 for the folder fallback.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const src = readFileSync(join(lair, 'src/backend/browser-target.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);

const pieces = [
  block('export function sentRemotely\\(', 'sentRemotely'),
  block('export function browserCallExtras\\(', 'browserCallExtras'),
  block('export function browserTargetOf\\(', 'browserTargetOf'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

let answers = [];
globalThis.__judge = {
  isNeutralFolder: () => false,
  withinPath: () => {
    if (answers.length === 0) throw new Error('judge: withinPath called more often than expected');
    return answers.shift();
  },
};
const prelude = 'const { isNeutralFolder, withinPath } = globalThis.__judge;\n';
const M = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(prelude + pieces.join('\n'))));

const OTHER_OPS = ['open', 'read', 'click', 'screenshot', 'close', 'downloads', 'fill-login', 'evaluate', 'devtools'];
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const FOLDER = '\u0000folder';

// The SentFrom a case's via codes stand for. rr picks remoteRun: 0 absent, 1 true, 2 false (only `true` counts).
function sentFrom(c) {
  const root = (via, rr) => (via === 1 ? { via: 'local', ...(rr === 1 ? { remoteRun: true } : rr === 2 ? { remoteRun: false } : {}) }
    : { via: 'remote', deviceId: 'dev' });
  if (c.via === 0) return undefined;
  if (c.via === 3) return { via: 'ai', root: root(c.rootVia, c.rr) };
  return root(c.via, c.rr);
}
const rrFlag = c => (c.rr === 1 ? 1 : 0);
const rootVia = c => (c.via === 3 ? c.rootVia : 0);

function answer(c) {
  if (c.k === 's') return M.sentRemotely(sentFrom(c)) ? 'T' : 'F';
  if (c.k === 'x') {
    const op = c.op === 1 ? 'list' : c.op === 2 ? 'board-shot' : c.other;
    const action = { op, ...(c.cand === 'absent' ? {} : { candidates: c.cand }) };
    const sf = sentFrom(c);
    const r = M.browserCallExtras(action, sf, c.port === null ? undefined : c.port);
    if ('sentFrom' in r && r.sentFrom !== sf) throw new Error('judge: sentFrom is not the request value');
    if ('port' in r && r.port !== c.port) throw new Error('judge: port is not the session port');
    return String(('remote' in r ? 1 : 0) + ('sentFrom' in r ? 2 : 0) + ('port' in r ? 4 : 0));
  }
  if (c.k === 'w') {
    const views = c.views.map(([removed, outOfRoot, copy, , dir], i) => ({
      stage: removed ? 'removed' : 'ready', ...(outOfRoot ? { outOfRoot: true } : {}), kind: copy ? 'copy' : 'worktree',
      dir, sourceRoot: 'r' + i,
    }));
    answers = c.views.filter(([r, o, k]) => !r && !o && !k).map(v => v[3] === 1);
    const r = M.browserTargetOf(FOLDER, [], views);
    if (answers.length) throw new Error('judge: withinPath answers left over');
    return r.key === FOLDER ? '-1' : String(Number(r.key.slice(1)));
  }
  if (c.k === 'd') {
    answers = c.projects.map(p => p[0] === 1);
    const r = M.browserTargetOf(FOLDER, c.projects.map(p => ({ path: p[1] })), []);
    if (answers.length) throw new Error('judge: withinPath answers left over');
    if (r.key === FOLDER) return '-1';
    const i = c.projects.findIndex(p => p[1] === r.key);
    if (i < 0) throw new Error('judge: key is no project path');
    return String(i);
  }
  throw new Error('judge: case kind ' + c.k);
}

function harnessLine(c) {
  if (c.k === 's') return `S ${c.via} ${rootVia(c)} ${rrFlag(c)}`;
  if (c.k === 'x') return `X ${c.op} ${c.cand === true ? 1 : 0} ${c.port === null ? 0 : 1} ${c.via} ${rootVia(c)} ${rrFlag(c)}`;
  if (c.k === 'w') return [`W ${c.views.length}`, ...c.views.map(([r, o, k, w, d]) => `${r} ${o} ${k} ${w} x${hex(d)}`)].join(' ');
  return [`D ${c.projects.length}`, ...c.projects.map(([w, p]) => `${w} x${hex(p)}`)].join(' ');
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) out.push(`${answer(c)}\t${harnessLine(c)}`);
process.stdout.write(out.join('\n') + '\n');
