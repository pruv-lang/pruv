// LMAP-EP output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout:
//   <harness line>\t<TS as written>\t<TS, comparePaths without darwin NFC>\t<TS, that and ASCII toLowerCase>
// The lair copy dir holds (run.py writes them): workspace.ts = PREAMBLE + workspace.ts lines 11-281 at 5ee126a9 (line 29
// rewritten for Node's strip-only TypeScript, README.md "Judge"), and pc-ts.ts / pc-kd2.ts / pc-spec.ts = path-compare.ts
// as written / without the darwin NFC line 40 (KD-2) / that and ASCII case at line 43 (KD-1). workspace.ts takes
// comparePaths / samePath from the column's copy (globalThis.__pc); withinPath / insideKey always come from the copy
// as written (host code). The fs, homedir, broad-scope and node:path calls read the case (globalThis.__case).
// The harness line carries the host facts, made here by the same host calls the TS makes (README.md "Entries").
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join, posix, win32 } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const real = await load('pc-ts.ts');
const columns = [real, await load('pc-kd2.ts'), await load('pc-spec.ts')];
const ws = await load('workspace.ts');
globalThis.__realpc = real;

const PLATFORM = ['win32', 'darwin', 'linux'];
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const ERRNO = { ENOENT: 1, ENOTDIR: 2, EACCES: 3, EPERM: 4 };
const errno = e => ERRNO[e?.code] ?? 5;
const b = v => (v ? '1' : '0');

// fake fs (same rules as the PREAMBLE in workspace.ts)
const CODES = ['', 'ENOENT', 'ENOTDIR', 'EACCES', 'EPERM', 'EIO', ''];
function fail(n) { const e = new Error('fs ' + n); if (CODES[n]) e.code = CODES[n]; throw e; }
const C = () => globalThis.__case;
const P = () => (C().plat === 0 ? win32 : posix);
const canonicalPath = p => { const v = C().canon[p]; if (v === undefined) fail(1); if (typeof v === 'number') fail(v); return v; };
const isDir = p => { const k = C().kind[p] ?? 'dir'; if (typeof k === 'number') fail(k); return k === 'dir'; };
const linkOf = p => { const v = C().link[p] ?? false; if (typeof v === 'number') fail(v); return v; };
const key = p => real.insideKey(p) ?? '';
const folded = p => (process.platform === 'darwin' || process.platform === 'win32' ? p.toLowerCase() : p);
const inside = (r, p) => real.withinPath(folded(r), folded(p));
const resolved = p => { try { return canonicalPath(p); } catch { return p; } };

// directory facts: err of the first failing call (canonicalPath, statSync), is_dir, the canonical ('' when it failed)
function dirFacts(path) {
  let canonical = '';
  try { canonical = canonicalPath(path); return { err: 0, isDir: isDir(canonical), canonical }; }
  catch (e) { return { err: errno(e), isDir: false, canonical }; }
}
function linkFacts(path) {
  try { return { err: 0, linked: linkOf(path) }; } catch (e) { return { err: errno(e), linked: false }; }
}
const homeKey = () => key(canonicalPath(C().home));

function facts(c) {
  switch (c.e) {
    case 'K': return `K ${c.plat} ${hx(key(c.a))} ${hx(key(c.b))}`;
    case 'V': {
      const d = dirFacts(c.path);
      const root = d.err === 0 && d.canonical === P().parse(d.canonical).root;
      return `V ${c.plat} ${hx(c.path)} ${d.err} ${b(d.isDir)} ${b(root)} ${hx(key(d.canonical))} ${hx(homeKey())}`;
    }
    case 'F': {
      const d = dirFacts(c.path), l = linkFacts(c.path);
      return `F ${c.plat} ${b(c.mine)} ${b(c.nows)} ${hx(key(c.root))} ${hx(c.path)} ${hx(d.canonical)} ${d.err} ${b(d.isDir)} `
        + `${l.err} ${b(l.linked)} ${hx(key(d.canonical))}`;
    }
    case 'S': {
      const r = dirFacts(c.root), rl = linkFacts(c.root);
      const root = r.err === 0 && r.canonical === P().parse(r.canonical).root;
      const d = dirFacts(c.path), l = linkFacts(c.path);
      return `S ${c.plat} ${hx(c.root)} ${hx(r.canonical)} ${r.err} ${b(r.isDir)} ${b(root)} ${hx(key(r.canonical))} `
        + `${hx(homeKey())} ${rl.err} ${b(rl.linked)} ${hx(c.path)} ${hx(d.canonical)} ${d.err} ${b(d.isDir)} ${l.err} `
        + `${b(l.linked)} ${hx(key(d.canonical))}`;
    }
    case 'O': {
      const d = dirFacts(c.path);
      return `O ${c.plat} ${hx(c.path)} ${d.err} ${b(d.isDir)} ${b(c.broad)}`;
    }
    case 'R': {
      const d = dirFacts(c.path);
      const parent = P().parse(c.path).dir;
      let parentOk = false, parentCanonical = '';
      try { parentCanonical = canonicalPath(parent); parentOk = isDir(parentCanonical); } catch { parentOk = false; }
      const pl = linkFacts(parent), l = linkFacts(c.path);
      const present = d.err === 0 && d.isDir;
      const canonical = present ? d.canonical : parentOk ? P().join(parentCanonical, P().basename(c.path)) : '';
      const home = canonicalPath(C().home);
      const root = canonical === P().parse(canonical).root;
      const system = !!(C().system[canonical] ?? null);
      const sensitive = C().sensitive.includes(canonical);
      const data = resolved(c.data);
      const overlap = inside(data, canonical) || inside(canonical, data);
      return `R ${c.plat} ${hx(c.path)} ${d.err} ${b(d.isDir)} ${hx(parent)} ${b(parentOk)} ${pl.err} ${b(pl.linked)} `
        + `${hx(parentCanonical)} ${l.err} ${b(l.linked)} ${hx(canonical)} ${b(root)} ${b(inside(canonical, home))} `
        + `${b(system)} ${b(sensitive)} ${b(overlap)}`;
    }
    case 'N': return `N ${hx(c.display.normalize('NFC'))}`;
    case 'M': return `M ${hx(c.display.normalize('NFC'))} ${c.flags.length ? c.flags.join(',') : '_'}`;
    default: throw new Error(`bad case ${c.e}`);
  }
}

// verdict codes (README.md "Verdicts")
const WIRE = {
  'wireWork.folder.absoluteRequired': 31, 'wireWork.folder.homeNotAllowed': 32, 'wireWork.folderRoot.absoluteRequired': 34,
  'wireWork.folderRoot.parentLinked': 35, 'wireWork.folderRoot.linkPath': 36, 'wireWork.folderRoot.tooWide': 37,
  'wireWork.folderRoot.systemFolder': 38, 'wireWork.folderRoot.secret': 39, 'wireWork.folderRoot.dataFolder': 40,
};
const PROBLEM = { missing: 1, denied: 3, other: 4, moved: 5, outside: 7 };
const LOCK = {
  'wireWork.lock.noWorkspace': 1, 'wireWork.lock.folder.caseDiffers': 2, 'wireWork.lock.folder.moved': 3,
  'wireWork.lock.folder.notDir': 4, 'wireWork.lock.folder.missing': 5, 'wireWork.lock.folder.denied': 6,
  'wireWork.lock.folder.other': 7, 'wireWork.lock.folder.outside': 8,
};
function codeOf(e) {
  if (e?.constructor?.name === 'WireError') {
    if (!(e.i18n.key in WIRE)) throw new Error(`unexpected wire key ${e.i18n.key}`);
    return WIRE[e.i18n.key];
  }
  if (e?.message === 'broad') return 33;
  if (e?.constructor?.name !== 'FolderProblem') throw e;
  const k = e.i18n?.key ?? '';
  if (k === 'wireWork.folder.rootCaseMismatch') return 26;
  if (k === 'wireWork.folder.rootChanged') return 25;
  let p = PROBLEM[e.problem];
  const inner = k.startsWith('wireWork.folder.rootFix.') ? e.i18n.vars.reason : k;
  if (e.problem === 'missing' && inner.endsWith('.notDir')) p = 2;
  if (e.problem === 'moved' && k === 'wireRequests.folder.caseOnly') p = 6;
  if (e.session) return p;
  return k.startsWith('wireWork.folder.rootFix.') ? 20 + p : 10 + p;
}
const lockOf = e => { const r = ws.folderLock(e); return r.i18n ? LOCK[r.i18n.key] : 0; };

function verdict(c) {
  const run = f => { try { f(); return 0; } catch (e) { return codeOf(e); } };
  switch (c.e) {
    case 'K': return b(ws.within(c.a, c.b));
    case 'V': return String(run(() => ws.validateWorkspace(c.path)));
    case 'O': return String(run(() => ws.validateOutsideProject(c.path, c.data, {})));
    case 'R': return String(run(() => ws.checkFolderRoot(c.path, c.data)));
    case 'F': case 'S': {
      let error = null;
      try {
        if (c.e === 'S') ws.sessionPathWithin(c.root, c.path);
        else if (c.mine) ws.pathWithinProject(c.root, c.path);
        else ws.delegationFolder(c.root, c.path);
      } catch (e) { error = e; codeOf(e); }
      const code = error ? codeOf(error) : 0;
      const lock = c.nows ? lockOf(new ws.WireError({ key: 'wireWork.lock.x' }, 's', 'no-workspace'))
        : error ? lockOf(error) : 0;
      return `${code}|${lock}|${b(ws.sessionFolderProblem(error))}|${b(ws.outsideProblem(error))}`;
    }
    case 'N': return hx(ws.realFolderName(c.display));
    case 'M': {
      C().mk = 0;
      try { const t = ws.createRealFolder(c.display, C().folderRoot, c.data, () => {}); return `${C().mk}|${hx(P().basename(t))}`; }
      catch (e) {
        const k = e.i18n?.key;
        if (k === 'wireRequests.service.folderRootTooManySame') return '0|-';
        if (k === 'wireRequests.service.realFolderCreateFailed') return `${C().mk}|${hx(P().basename(e.i18n.vars.path))}`;
        throw e;
      }
    }
    default: throw new Error(`bad case ${c.e}`);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) {
  globalThis.__case = c;
  Object.defineProperty(process, 'platform', { value: PLATFORM[c.plat ?? 2], configurable: true });
  globalThis.__pc = real;
  const row = [facts(c)];
  for (const col of columns) { globalThis.__pc = col; row.push(verdict(c)); }
  out.push(row.join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
