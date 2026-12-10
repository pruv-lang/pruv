// LMAP-BR output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>\t<host>` line
// per case.
// run.py's lair copy holds (all asserted against the Lair checkout at dc75b4738, README "Pieces"):
//   lair.ts   src/backend/system-resources/disks.ts lines 14, 19-38, 40-44, 46-57, 59-64, 66-86, 88-89 as written, plus
//             glue: the real `basename` (node:path), stand-ins for runCommand / systemPowerShellPath /
//             POWERSHELL_TIMEOUT_MS and readFile / readdir / readlink fed by setters, and one export line
//   spec1.ts  lair.ts with KD-1 (`trim()` is ASCII 9..13 and 32: the Windows line and the three diskutil values)
//   spec.ts   spec1.ts with KD-2 (`\s` / `\S` in the df line regex are ASCII)
//   fix.ts    spec.ts with KD-3 (a run of `\ooo` escapes is the UTF-8 bytes the kernel wrote) and KD-4 (a run of
//             `\xhh` escapes is UTF-8 bytes): what the TS meant, not what the port does
// The kd column: KD1 when lair.ts and spec1.ts differ, KD2 when spec1.ts and spec.ts differ, KD3 / KD4 when spec.ts and
// fix.ts differ on unescapeMount / unescapeLabel (tags joined by '+'), '-' otherwise. The port is judged against
// spec.ts (the TS column differs only on KD1 / KD2 rows).
// `host` (X cases): the label targets the host hands the port, `basename(readlink(...))` per label ('' when readlink
// failed or gave ''), as a text list; '-' for other cases.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a bool 0 / 1, a text
// list '-' or `k<hex>` items joined by ','; a disk list is `<names>|<paths>`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { basename, join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = { ts: await load('lair.ts'), spec1: await load('spec1.ts'), spec: await load('spec.ts'), fix: await load('fix.ts') };

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const list = l => (l === '-' ? [] : l.split(',').map(k => unhex(k.slice(1) || '-')));
const lst = v => (v.length ? v.map(s => 'k' + (s === '' ? '' : Buffer.from(s, 'utf8').toString('hex'))).join(',') : '-');
const disks = l => (l === null ? 'null' : lst(l.map(e => e.name)) + '|' + lst(l.map(e => e.path)));

async function one(m, c) {
  switch (c.p) {
    case 'S': return m.LINUX_SKIP_MOUNT.test(unhex(c.v)) ? '1' : '0';
    case 'F': return m.LINUX_SKIP_FS.has(unhex(c.v)) ? '1' : '0';
    case 'T': return [...m.LINUX_SKIP_FS].map(hx).join(',') + '|' + m.LINUX_SKIP_FS.size;
    case 'U': return hx(m.unescapeMount(unhex(c.v)));
    case 'B': return hx(m.unescapeLabel(unhex(c.v)));
    case 'X': // discoverLinux: /proc/self/mounts, the by-label names and their readlink targets (null: readlink fails)
      m.setLinux(unhex(c.text), list(c.labels), c.targets.map(t => (t === null ? null : unhex(t))));
      return disks(await m.discoverLinux());
    case 'M': // discoverMac: the df output, diskutil info per mount (absent: the command fails), diskutil info /
      m.setMac(unhex(c.df), list(c.mounts), list(c.infos), c.sys === null ? null : unhex(c.sys));
      return disks(await m.discoverMac());
    case 'W':
      m.setWindows(unhex(c.out));
      return disks(await m.discoverWindows());
    default: throw new Error('bad case ' + c.p);
  }
}

function host(c) {
  if (c.p !== 'X') return '-';
  return lst(c.targets.map(t => (t === null ? '' : basename(unhex(t)))));
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) {
  const r = {};
  for (const [k, m] of Object.entries(mods)) r[k] = await one(m, c);
  const kd = [];
  if (r.ts !== r.spec1) kd.push('KD1');
  if (r.spec1 !== r.spec) kd.push('KD2');
  if (r.spec !== r.fix) {
    if (c.p === 'U') kd.push('KD3');
    else if (c.p === 'B') kd.push('KD4');
    else if (c.p === 'X') {
      // which unescape made the difference: rerun fix with one of the two fixes put back
      kd.push(...(await m_kd(c, r.spec)));
    } else kd.push('KD?');
  }
  out.push([r.ts, r.spec, kd.length ? kd.join('+') : '-', host(c)].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');

// an X case that differs between spec and fix: KD3 when the mount fix alone changes it, KD4 when the label fix alone does
async function m_kd(c, want) {
  const tags = [];
  for (const [tag, which] of [['KD3', 'fixMount'], ['KD4', 'fixLabel']]) {
    mods.fix.setFixes(which === 'fixMount', which === 'fixLabel');
    if ((await one(mods.fix, c)) !== want) tags.push(tag);
  }
  mods.fix.setFixes(true, true);
  return tags.length ? tags : ['KD?'];
}
