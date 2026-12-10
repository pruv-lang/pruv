// LMAP-AR / LMAP-XZ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<expected>\t<kd>` line
// per case. run.py's lair copy holds lair.ts: numbered line ranges of the pinned Lair files (dc75b4738), each asserted
// by number and sha256 (run.py RANGES): READ_OUTPUT_BYTES, the EngineLanguage / EngineTextEntry / engineText lines of
// src/shared/engine-text.ts, the seven RT entries inside a `const RT = { ... }` glue, and
// src/desktop/browser/read-markdown.ts l10 MdArea and l371-406 MdCopy, mdCopyFits, mdPage. Node strips the types and
// runs the lines as written. No Electron / node import of the Lair files is loaded.
// Encodings (harness.rs prints the same): a page is the hex of its UTF-8 bytes (Buffer.from: a lone surrogate is
// EF BF BD, README KD-2); mdCopyFits is true / false; a chain (pages read from 0 by following each
// `next offset=N`) is the pages' hex joined with `,`. Offsets arrive already converted by run.py (README, host
// conversion), so TS and the port get the same number.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const LANG = ['ko', 'en', 'ja', 'zh'];
const AREA = ['main', 'article', 'body', 'whole'];

const { texts, cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const TEXTS = texts.map(unhex);

const copyOf = c => ({ sessionId: 's1', doc: 7, whole: false, area: AREA[c.area], text: TEXTS[c.t], truncated: c.tr === 1, frames: c.fr });

// The caller's next offset: the number in the last line's `offset=N)`.
const nextOf = page => {
  const m = /offset=(\d+)\)$/.exec(page);
  return m ? Number(m[1]) : -1;
};

// null in the case file = the field is absent (undefined)
const revision = v => v === null ? undefined : v;

const lines = cases.map(c => {
  let lone = false;
  const page = (copy, off) => {
    const p = ts.mdPage(copy, off, unhex(c.head), LANG[c.lang]);
    if (!p.isWellFormed()) lone = true;
    return p;
  };
  let out;
  switch (c.p) {
    case 'P': out = hx(page(copyOf(c), Number(c.off))); break;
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
      const copy = c.has ? { sessionId: unhex(c.cs), doc: c.cd, whole: c.cw === 1, secretRevision: revision(c.cr), area: 'main', text: '', truncated: false, frames: 0 } : null;
      out = String(ts.mdCopyFits(copy, { sessionId: unhex(c.ks), doc: c.kd, whole: c.kw === 1, secretRevision: revision(c.kr) }));
      break;
    }
    default: throw new Error('bad case ' + c.p);
  }
  // KD-2: a page holds a lone surrogate (equal after UTF-8)
  return `${out}\t${lone ? 'KD2' : '-'}`;
});
process.stdout.write(lines.join('\n') + '\n');
