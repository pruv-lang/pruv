// LMAP-EG output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/reply-paths.ts at 654d6c67 (LMAP-O form: run.py checks every cut piece is a
// run of lines of the copy) with the types stripped. The imports of the file are replaced by judge stand-ins:
//  - isAbsolute: node:path win32 or posix by the case platform (0 win32, else posix).
//  - fs (existsSync, lstatSync, readdirSync) over an in-memory tree given by the case; join / relative are posix.
//  - resolve / homedir / fileURLToPath record which branch of pathInTexts ran (1 file URL, 3 home, 5 absolute,
//    6 relative) and with what argument; WireError carries the wire key.
// Per case it prints `<expected>\t<harness line>`; strings go to the ports as UTF-8 hex (`x<hex>`).
import { readFileSync } from 'node:fs';
import { join as pjoin, posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const src = readFileSync(pjoin(lair, 'src/backend/reply-paths.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const decodedLine = line('  const decoded = ', 'decoded line');
const pieces = [
  block('export function appearsAsPath\\(', 'appearsAsPath'),
  line('export const NETWORK_PATH = ', 'NETWORK_PATH'),
  block('export function replyPathRoots\\(', 'replyPathRoots'),
  line('export const outsideRel = ', 'outsideRel'),
  line('const SKIP_DIRS = ', 'SKIP_DIRS'),
  line('type SuffixBest = ', 'SuffixBest'),
  block('function findBySuffix\\(', 'findBySuffix'),
  block('export function replyPathElsewhere\\(', 'replyPathElsewhere'),
  block('function pathInTexts\\(', 'pathInTexts'),
  decodedLine,
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

const host = `
import { win32, posix } from 'node:path';
let PLAT = 1; export const setPlat = p => { PLAT = p; };
const isAbsolute = s => (PLAT === 0 ? win32 : posix).isAbsolute(s);
let FS = new Map(); export const setFs = m => { FS = m; };
const existsSync = p => FS.has(p);
const lstatSync = p => { const e = FS.get(p); if (!e) throw new Error('ENOENT'); return { isFile: () => e.kind === 'f' }; };
const readdirSync = d => {
  const e = FS.get(d);
  if (!e || e.kind !== 'd') throw new Error('ENOTDIR');
  return e.children.map(n => { const k = FS.get(posix.join(d, n)).kind; return { name: n, isDirectory: () => k === 'd', isFile: () => k === 'f' }; });
};
const join = posix.join, relative = posix.relative;
export const PROJ = '\\u0001PROJ';
export let CALL = null;
const homedir = () => '\\u0001HOME';
const resolve = (...a) => { CALL = a.length === 1 ? [5, a[0]] : a[0] === homedir() ? [3, a[1]] : [6, a[1]]; return 'R'; };
const fileURLToPath = u => { CALL = [1, u]; return 'U'; };
export class WireError extends Error { constructor(key) { super(key); this.key = key; } }
const wire = k => k;
const workerDirectory = () => { throw new Error('judge: workerDirectory not used'); };
export function hostDecoded(value) {
${decodedLine}
  return decoded;
}
`;
const source = host + pieces.slice(0, 9).join('\n') + '\nexport { pathInTexts };\n';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(source)));

const x = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const clean = s => s === Buffer.from(s, 'utf8').toString('utf8');
const WIRE = {
  'wireExtra.files.replyPathInvalid': 'invalid',
  'wireExtra.files.replyPathNotFound': 'notfound',
  'wireExtra.files.remoteFileUrlDenied': '2',
  'wireExtra.files.networkPathDenied': '4',
};

function fsOf(entries) {
  const map = new Map();
  for (const [p, kind] of entries) {
    if (map.has(p)) throw new Error(`judge: duplicate fs entry ${p}`);
    map.set(p, { kind, children: [] });
    const cut = p.lastIndexOf('/');
    map.get(cut === 0 ? '/' : p.slice(0, cut))?.children.push(p.slice(cut + 1));
  }
  return map;
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const strs = Object.values(c).flat(2).filter(v => typeof v === 'string');
  if (!strs.every(clean)) throw new Error(`judge: case is not UTF-8 clean: ${JSON.stringify(c)}`);
  m.setPlat(c.plat ?? 1);
  if (c.op === 'A') {
    out.push(`${m.appearsAsPath(c.text, c.form) ? 1 : 0}\tA ${x(c.text)} ${x(c.form)}`);
  } else if (c.op === 'U') {
    out.push(`${x(encodeURI(c.v))}\tU ${x(c.v)}`);
  } else if (c.op === 'O') {
    out.push(`${m.outsideRel(c.rel) ? 1 : 0}\tO ${c.plat} ${x(c.rel)}`);
  } else if (c.op === 'P') {
    const decoded = m.hostDecoded(c.value);
    let want;
    try {
      m.pathInTexts(c.texts, c.value, m.PROJ);
      const [kind, arg] = m.CALL;
      want = `${kind}:${x(arg)}`;
    } catch (e) {
      if (!(e instanceof m.WireError) || !WIRE[e.key]) throw e;
      want = WIRE[e.key];
    }
    out.push(`${want}\tP ${c.plat} ${x(c.value)} ${x(decoded)} ${c.texts.map(x).join(' ')}`.trimEnd());
  } else if (c.op === 'R') {
    const session = { id: 'S', projectPath: c.project, delegations: c.dirs.map(directory => ({ directory })) };
    const all = c.children.map(projectPath => ({ parent: { sessionId: 'S' }, projectPath }));
    const got = m.replyPathRoots(session, all, () => false);
    // The host flattens in the TS order (own delegation, children, delegations) and drops empty directories.
    const flat = [...c.children, ...c.dirs.filter(Boolean)];
    out.push(`${got.length ? got.map(x).join(',') : '-'}\tR ${x(c.project)} ${flat.map(x).join(' ')}`.trimEnd());
  } else if (c.op === 'E') {
    m.setFs(fsOf(c.fs));
    const got = m.replyPathElsewhere(c.abs, c.project, () => c.roots);
    const rel = posix.relative(c.project, c.abs);
    out.push(`${x(got)}\tE ${x(c.abs)} ${x(c.project)} ${x(rel)} ${c.roots.length} ${c.roots.map(x).join(' ')} `
      + c.fs.map(([p, k]) => k + x(p)).join(' '));
  } else {
    throw new Error(`judge: unknown op ${c.op}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
