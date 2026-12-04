// LMAP-AR output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts (the exact source lines at 6b68cbdf, asserted line by line: READ_OUTPUT_BYTES, the
// EngineLanguage / EngineTextEntry / engineText lines of src/shared/engine-text.ts, the seven RT entries inside a
// `const RT = { ... }` glue, and src/desktop/browser/read-markdown.ts l9 MdArea and l346-378 MdCopy, mdCopyFits,
// mdPage) and spec.ts, which is lair.ts with the port's rule (README KD-1: a NaN offset reads as 0). Node strips the
// types and runs the lines as written. No Electron / node import of the Lair files is loaded.
// Encodings (harness.rs prints the same): a page is the hex of its UTF-8 bytes (Buffer.from: a lone surrogate is
// EF BF BD, README KD-2); mdCopyFits is true / false; a chain (pages read from 0 by following each
// `next offset=N`) is the pages' hex joined with `,`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const f64 = h => Buffer.from(h, 'hex').readDoubleBE(0);
const LANG = ['ko', 'en', 'ja', 'zh'];
const AREA = ['main', 'article', 'body', 'whole'];

const { texts, cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const TEXTS = texts.map(unhex);

function copyOf(c) {
  return { sessionId: 's1', doc: 7, whole: false, area: AREA[c.area], text: TEXTS[c.t], truncated: c.tr === 1, frames: c.fr };
}

// The caller's next offset: the number in the last line's `offset=N)`.
const nextOf = page => {
  const m = /offset=(\d+)\)$/.exec(page);
  return m ? Number(m[1]) : -1;
};

function one(m, c) {
  let bad = false;
  const page = (copy, off) => {
    const p = m.mdPage(copy, off, unhex(c.head), LANG[c.lang]);
    if (!p.isWellFormed()) bad = true;
    return p;
  };
  let out;
  switch (c.p) {
    case 'P': out = hx(page(copyOf(c), f64(c.off))); break;
    case 'C': {
      const copy = copyOf(c);
      const pages = [];
      let off = 0;
      for (;;) {
        const p = page(copy, off);
        pages.push(hx(p));
        const next = nextOf(p);
        if (next < 0) break;
        if (pages.length > 100000) throw new Error('chain does not end');
        off = next;
      }
      out = pages.join(',');
      break;
    }
    case 'F': {
      const copy = c.has ? { sessionId: unhex(c.cs), doc: c.cd, whole: c.cw === 1, area: 'main', text: '', truncated: false, frames: 0 } : null;
      out = String(m.mdCopyFits(copy, { sessionId: unhex(c.ks), doc: c.kd, whole: c.kw === 1 }));
      break;
    }
    default: throw new Error('bad case ' + c.p);
  }
  return [out, bad];
}

const lines = cases.map(c => {
  const [a, badA] = one(ts, c);
  const [b, badB] = one(spec, c);
  // KD-1: the TS and spec columns differ (NaN offset); KD-2: a page holds a lone surrogate (equal after UTF-8)
  const kd = a !== b ? 'KD1' : (badA || badB) ? 'KD2' : '-';
  return `${a}\t${b}\t${kd}`;
});
process.stdout.write(lines.join('\n') + '\n');
