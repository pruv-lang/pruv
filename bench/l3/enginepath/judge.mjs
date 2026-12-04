// LMAP-BY output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts. lair.ts is a host prelude (homedir / process.platform / join / delimiter /
// shellGuardFolder as settable values, `setHost` to set them) and then the exact source lines of
// src/backend/engine-path.ts 9-109 at 653ace14 (asserted line by line), with one export line. spec.ts is lair.ts with the
// port's rules (README KD rows). Node strips the types and runs the lines as written. Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const PLATFORMS = ['darwin', 'linux', 'win32', 'freebsd'];
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hexList = h => h === '-' ? [] : h.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1)));
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const list = xs => xs.map(x => 'k' + dig(x)).join(',') || '-';
const FIELDS = ['claudeOfficial', 'claudeNative', 'npmBin', 'winget', 'codexNative', 'grokOfficial'];

function one(m, c) {
  switch (c.p) {
    case 'B': m.setHost(unhex(c.home), PLATFORMS[c.platform], undefined, ':'); return list(m.commonBinFolders());
    case 'P': {
      m.setHost(unhex(c.home), PLATFORMS[c.platform], c.hg ? unhex(c.guard) : undefined, unhex(c.delim));
      const env = { PATH: unhex(c.cur) };
      const out = m.withEngineFolders(env, hexList(c.extra), hexList(c.prepend));
      return out === env ? 'N' : 'S' + dig(out.PATH);
    }
    case 'R': return list(m.npmPackageRoots({ win32: !!c.w }, unhex(c.bin), unhex(c.scope), unhex(c.name)));
    case 'F': return dig(m.claudeNativeFile({ win32: !!c.w }, unhex(c.x)));
    case 'A': return dig(m.appDataNpmBin({ win32: !!c.w }, unhex(c.x)));
    case 'W': return dig(m.wingetLinksDir({ win32: !!c.w }, unhex(c.x)));
    case 'X': return list(m.codexNativeCandidates({ win32: !!c.w }, unhex(c.x), c.arm ? 'arm64' : 'x64', PLATFORMS[c.platform]));
    case 'S': return dig(m.windowsPathAssemblySample(unhex(c.home), unhex(c.app), unhex(c.local))[FIELDS[c.field]]);
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);
