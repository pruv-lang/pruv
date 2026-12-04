// LMAP-BQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<kd4>\t<kd1>\t<kd2>\t<spec>`
// line per case. run.py's lair copy holds lair.ts (the exact source lines of src/backend/engine-latest.ts and
// src/backend/migrate/markdown-file.ts at 62c32494, asserted piece by piece, after a prelude that gives the module
// imports: readFileSync, a platform-switched Node `join`, homedir / wire / WireError stubs and the KD-4 cut), kd4.ts
// (KD-4: the 300-unit title cut never splits a surrogate pair), kd1.ts (+ KD-1: `trim()` of ASCII white space),
// kd2.ts (+ KD-2: core numbers of 1 to 15 digits) and spec.ts (+ KD-3: numeric prerelease ids compared by exact value).
// Case args are the harness.rs tokens: texts `-` or chunks `<hex>*<count>`, flags 0 / 1, platform 0 darwin, 1 win32,
// 2 linux, 3 freebsd. Outputs (harness.rs prints the same): P `S<major>|<minor>|<patch>|<pre hex or _>` or `N`;
// V the number or `N`; K the hex or `N` (pick throws); H 0 none, 1 latest, 2 stable, 3 unknown; D / M / T hex.
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('lair.ts'), await load('kd4.ts'), await load('kd1.ts'), await load('kd2.ts'), await load('spec.ts')];

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const PLATFORMS = ['darwin', 'win32', 'linux', 'freebsd'];
const dir = mkdtempSync(join(lair, 'channel-'));
const file = join(dir, 'settings.json');

function one(m, c) {
  const a = c.args;
  switch (c.p) {
    case 'P': {
      const r = m.parseSemver(a[0] === '1' ? textOf(a[1]) : undefined);
      return r ? `S${r.core.join('|')}|${r.pre.length ? hex(r.pre.join('.')) : '_'}` : 'N';
    }
    case 'V': {
      const r = m.compareVersions(a[0] === '1' ? textOf(a[1]) : undefined, a[2] === '1' ? textOf(a[3]) : undefined);
      return r === undefined ? 'N' : String(r);
    }
    case 'K': {
      try { return hex(m.pick(a[0] === '1' ? textOf(a[1]) : c.v)); }
      catch (error) { if (error instanceof m.WireError) return 'N'; throw error; }
    }
    case 'H': {
      writeFileSync(file, c.j);
      const r = m.readChannelFile(file);
      if (r === 'none') return '0';
      if ('unknown' in r) return '3';
      return r.channel === 'latest' ? '1' : r.channel === 'stable' ? '2' : 'X' + hex(r.channel);
    }
    case 'D': {
      m.setPlatform(PLATFORMS[Number(a[3])]);
      return hex(m.claudeConfigDir(textOf(a[2]), a[0] === '1' ? { CLAUDE_CONFIG_DIR: textOf(a[1]) } : {}));
    }
    case 'M': return hex(m.managedOf(PLATFORMS[Number(a[0])]));
    case 'T': return hex(m.titleOf(textOf(a[0]), textOf(a[1])));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
try {
  for (const c of cases) process.stdout.write(mods.map(m => one(m, c)).join('\t') + '\n');
} finally { rmSync(dir, { recursive: true, force: true }); }
