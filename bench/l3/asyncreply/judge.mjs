// LMAP-BC output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact source lines at 5a1b2e62, asserted line by line: src/shared/async-reply.ts
// lines 6-12 and 15-39, plus one appended line exporting the constants and clipQuestion) and spec.ts, which is lair.ts
// with the port's rule (README KD-1: an ASCII `trim()` of the answer). The i18n imports (lines 3-4) are not copied, so
// nothing else is loaded. Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex UTF-8 (`-` empty); `C` -> OPEN, CLOSE, ITEM_KIND as hex and
// QUESTION_BYTES, `,`-joined; `Q` -> clipQuestion as hex; `B` -> buildAsyncReply as hex.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');

function one(m, c) {
  switch (c.p) {
    case 'C': return [hex(m.OPEN), hex(m.CLOSE), hex(m.ITEM_KIND), m.QUESTION_BYTES].join(',');
    case 'Q': return hex(m.clipQuestion(textOf(c.q)));
    case 'B': {
      const entries = c.e.map(([itemId, index, question, answer]) =>
        ({ itemId: unhex(itemId), index, question: textOf(question), answer: unhex(answer) }));
      const before = JSON.stringify(entries);
      const r = m.buildAsyncReply(entries);
      if (JSON.stringify(entries) !== before) throw new Error('buildAsyncReply changed its entries');
      return hex(r);
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);
