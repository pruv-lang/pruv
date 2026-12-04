// LMAP-AV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts. lair.ts is a stub prelude (parseAgyLine returns the line it gets; wire /
// wireLocal render the copied wireExtra.agy table lines as wire.ts 31-34 and 163-186 do for these keys), then the exact
// source lines at b90b6c53 (asserted line by line: src/backend/agy-stream.ts 15-16, 35-40, 126-147, 149-164 and
// src/shared/i18n/wire-extra.ts 47-52, 182-187), one probe edit (`get buffer()` next to `get overflow()`, so the judge
// sees the buffer a push leaves) and one export line. spec.ts is lair.ts with the port's rules (README KD-1..KD-4).
// Node strips the types and runs the lines as written. Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const KINDS = ['read', 'search', 'list', 'command', 'web', 'edit', 'other'];  // src/shared/schedule-lists.ts:14
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
// chunks `<hex>*<count>` joined by `+` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split('+').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const hexList = h => h === '-' ? [] : h.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1)));
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig). A lone surrogate encodes as EF BF BD.
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const LANG = ['ko', 'en'];

function one(m, c) {
  switch (c.p) {
    case 'C': return String(m.MAX_LINE);
    case 'S': {
      let got = [];
      const parser = m.createAgyParser(e => got.push(e.line));
      const out = [];
      for (const ch of c.chunks) {
        got = [];
        parser.push(textOf(ch));
        out.push(`L${got.map(dig).join(',')}|${dig(parser.buffer)}|${parser.overflow ? 1 : 0}`);
      }
      got = [];
      parser.end();
      if (got.length > 1) throw new Error('end handled two lines');
      out.push(got.length ? `E${dig(got[0])}` : 'N');
      return out.join(';');
    }
    case 'K': {
      const k = m.agyActivityKind(unhex(c.name));
      return typeof k === 'string' && KINDS.includes(k) ? String(KINDS.indexOf(k)) : `X${typeof k}`;
    }
    case 'D': return hx(m.deniedName({ action: unhex(c.action), displayName: unhex(c.display) }, LANG[c.lang]));
    case 'N': {
      const acts = hexList(c.acts), names = hexList(c.names);
      return hx(m.deniedNote(acts.map((action, k) => ({ action, displayName: names[k] })), LANG[c.lang]));
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);
