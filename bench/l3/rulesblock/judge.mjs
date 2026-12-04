// LMAP-AB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case.
// run.py's lair copy holds rules.ts: the exact lines 6-108 of src/backend/common-rules.ts at 657ef63e (asserted line
// by line), its `node:crypto` import, and stubs for the i18n `wire` / `WireError` import (the error key is kept on the
// thrown error). spec.ts is the same text with the KD-1 rule: JS `\s` and `trim()` read as ASCII whitespace only.
// Canonical lines: F: `B <start> <end> <hash hex> <body hex> <start hex> <end hex>` | `N` | `E<code>`;
// A / R: `O<hex>` | `E<code>`; D: 0 / 1; Z: normalizeBody hex; H: blockHash hex.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(join(lair, 'rules.ts')).href);
const spec = await import(pathToFileURL(join(lair, 'spec.ts')).href);

const CODE = { 'wireWork.rules.blockMultiple': 2, 'wireWork.rules.blockNested': 3, 'wireWork.rules.blockNoEnd': 4 };
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const unhex = h => Buffer.from(h, 'hex').toString('utf8');

function code(e) {
  if (!(e && e.wire in CODE)) throw e;
  return 'E' + CODE[e.wire];
}

function line(m, c) {
  const a = unhex(c.a), b = unhex(c.b ?? '');
  switch (c.p) {
    case 'F': {
      const r = m.findBlock(a);
      if (r.error) return 'E' + CODE[r.errorI18n];
      if (!r.block) return 'N';
      const k = r.block;
      return ['B', k.startLine, k.endLine, hex(k.markerHash), hex(k.body), hex(k.startText), hex(k.endText)].join(' ');
    }
    case 'A': try { return 'O' + hex(m.applyBlock(a, b)); } catch (e) { return code(e); }
    case 'R': try { return 'O' + hex(m.removeBlock(a)); } catch (e) { return code(e); }
    case 'D': return m.blockEdited(a, b) ? '1' : '0';
    case 'Z': return hex(m.normalizeBody(a));
    case 'H': return hex(m.blockHash(a));
  }
  throw new Error(`bad case ${c.p}`);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) out.push(`${line(ts, c)}|${line(spec, c)}`);
process.stdout.write(out.join('\n') + '\n');
