// LMAP-FA judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts: a host prelude (posix basename, WireError / wire / wireOf, the limit, a
// per-case world for realpathSync and validateOutsideProject) and then the exact source lines of
// src/backend/project-folders.ts and path-compare.ts at 67a8cfa4 (asserted line by line). spec.ts is lair.ts with the
// port's rules (README KD rows). `platform` is read at module load, so each file is loaded twice: darwin and linux.
// Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
async function load(f, pf) {
  globalThis.__PF = pf;
  return import(pathToFileURL(join(lair, f)).href + '?' + pf);
}
const mods = {
  ts: { d: await load('lair.ts', 'darwin'), l: await load('lair.ts', 'linux') },
  spec: { d: await load('spec.ts', 'darwin'), l: await load('spec.ts', 'linux') },
};

const ENGINES = ['other', 'claude', 'codex', 'agy', 'qwen', 'opencode', 'grok', 'kiro'];
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hexList = h => h === '-' ? [] : h.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1)));
const numList = h => h === '-' ? [] : h.split(',').map(Number);
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex') || '-';
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const list = xs => xs.map(x => 'k' + dig(x)).join(',') || '-';
const engine = n => ENGINES[n] ?? 'other';

// A thrown error: a projectFolders wire text as `X<key> <code|-> <arg>=<dig>..`, anything else (rethrown host error)
// as `R<path dig>`.
function err(e) {
  const t = e?.i18n;
  if (!t || !t.key.startsWith('wireWork.projectFolders.')) return 'R' + dig(t?.args?.path ?? e.message);
  return ['X' + t.key, e.code ?? '-', ...Object.entries(t.args ?? {}).map(([k, v]) => `${k}=${dig(String(v))}`)].join(' ');
}

function world(m, c) {
  const kk = hexList(c.kk), kv = numList(c.kv), ck = hexList(c.ck), cv = hexList(c.cv);
  const base = unhex(c.base);
  m.setWorld(c.bfail ? [] : [[base, unhex(c.breal)]], c.bfail ? [base] : [], kk.map((k, i) => [k, kv[i]]),
    ck.map((k, i) => [k, cv[i]]));
  return base;
}

function one(m, c) {
  try {
    switch (c.p) {
      case 'N': return err(m.projectFoldersMissingError(hexList(c.names)));
      case 'V': {
        const base = world(m, c);
        return list(m.validateProjectFolders(base, hexList(c.folders), { dataDirectory: '/data' }, hexList(c.stored),
          { broad: !!c.broad }));
      }
      case 'C': {
        const base = world(m, c);
        const r = m.checkRunFolders(base, hexList(c.folders), { dataDirectory: '/data' });
        return 'F' + list(r.folders) + ' M' + list(r.missing);
      }
      case 'P': {
        const base = world(m, c);
        const r = m.pinRunFolders(engine(c.engine), c.has ? { path: base, folders: hexList(c.folders).map(path => ({ path })) }
          : undefined, !!c.omit, { dataDirectory: '/data' });
        return r === undefined ? 'U' : list(r);
      }
      default: throw new Error('bad case ' + c.p);
    }
  } catch (e) {
    if (String(e?.message).startsWith('bad case')) throw e;
    return err(e);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) {
  const pf = c.pf ?? 'l';
  out.push(`${one(mods.ts[pf], c)}\t${one(mods.spec[pf], c)}\n`);
}
process.stdout.write(out.join(''));
