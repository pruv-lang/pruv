// LMAP-BN output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: the exact lines of src/backend/write-guard.ts at 62c32494 (asserted line by line:
// REASON, DEVICE, isGitPart, windowsUnknown; checkWritePath's `no` and l38; l45..l55 sepRe .. the head loop; l57 the
// names; l89 the .git test) inside glue fns that give the lines their free names (`process` is a parameter, so
// `process.platform` picks posix or win32; `realCwd`/`realRoot` are markers). node:fs and node:path are never loaded.
// spec.ts = lair.ts with KD-2: the win32 `toLowerCase()` of norm (l50) and full (l53) is ASCII A-Z.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (`-` when empty); a bool is 0 / 1; a
// name list is its hex texts joined by `,` (`-` when empty).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const list = v => (v.length ? v.map(hx).join(',') : '-');
const unlist = h => (h === '-' ? [] : h.split(',').map(unhex));
const PLATFORM = ['darwin', 'win32'];
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  switch (w[0]) {
    case 'C': { // REASON
      const r = m.REASON;
      return [hx(r.unknown), hx(r.outside), hx(r.link), hx(r.git)].join('|');
    }
    case 'D': return String(m.DEVICE.test(unhex(w[1])) ? 1 : 0);
    case 'G': return String(m.isGitPart(unhex(w[1])) ? 1 : 0);
    case 'W': return String(m.windowsUnknown(unhex(w[1])) ? 1 : 0);
    case 'T': return String(m.precheck(unhex(w[1])) ? 1 : 0);
    case 'H': { // platform given target: norm(given) | full | matched | tail offset | names | names.some(isGitPart)
      const r = m.headNames({ platform: PLATFORM[Number(w[1])] }, unhex(w[2]), unhex(w[3]));
      return [hx(r.head), hx(r.full), r.matched ? 1 : 0, r.offset, list(r.names), m.hasGit(r.names) ? 1 : 0].join('|');
    }
    case 'L': return String(m.hasGit(unlist(w[1])) ? 1 : 0);
    default: throw new Error('bad case ' + w[0]);
  }
}

const lines = cases.map(c => {
  const a = one(ts, c);
  const b = one(spec, c);
  return `${a}\t${b}\t${a !== b ? 'KD2' : '-'}`;
});
process.stdout.write(lines.join('\n') + '\n');
