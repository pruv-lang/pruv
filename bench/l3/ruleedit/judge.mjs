// LMAP-BG output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case.
// run.py's lair copy holds edit.ts: the exact lines 16, 28, 78 and 83-146 of src/backend/migrate/work-rules.ts at Lair
// dc75b4738 (each range asserted by SHA-256; its node:crypto / fs / path / Electron imports are not loaded), importing
// common.ts: lines 3-4 and 6-108 of src/backend/common-rules.ts (the LMAP-AB copy). spec.ts / common-spec.ts are the same
// text with the KD-1 rule: JS `\s` and `trim()` read as ASCII whitespace only.
// Canonical lines: N: C | L; C: count; T / B / P / W / O / X: hex; K / H: 0 | 1; M: N | S<hex>;
// L: V<hex,hex,...> (V alone for none); Z: count.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(join(lair, 'edit.ts')).href);
const spec = await import(pathToFileURL(join(lair, 'spec.ts')).href);

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const unhex = h => Buffer.from(h, 'hex').toString('utf8');

function line(m, c) {
  const a = unhex(c.a), b = unhex(c.b), d = unhex(c.d);
  switch (c.p) {
    case 'N': return m.newlineOf(a) === '\r\n' ? 'C' : 'L';
    case 'C': return String(m.lineCount(a));
    case 'T': return hex(m.flat(a));
    case 'K': return m.contains(a, b) ? '1' : '0';
    case 'M': { const r = m.commentOf(a); return r === undefined ? 'N' : 'S' + hex(r); }
    case 'B': return hex(m.bodyOf(a));
    case 'P': return hex(m.appendPiece(a, c.f ? b : undefined, d));
    case 'L': return 'V' + m.blockLinesOf(a).map(hex).join(',');
    case 'W': return hex(m.replaceWithLink(a, b));
    case 'O': return hex(m.keepBlockOnly(a));
    case 'H': return m.hasMarker(a) ? '1' : '0';
    case 'X': return hex(m.excerptOf(a));
    case 'Z': return String((a.match(m.HIDDEN) ?? []).length);
  }
  throw new Error(`bad case ${c.p}`);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) out.push(`${line(ts, c)}|${line(spec, c)}`);
process.stdout.write(out.join('\n') + '\n');
