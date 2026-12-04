// LMAP-CP output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted against the Lair checkout at f5eacd9d, README "Pieces"):
//   src/documents/versions.ts line 1 (createHash import), 6-13 (PARTS), 16 (EXTRACTOR_REVISION), 24 (sha256) and 33
//   (VERSION_PATTERN) as written; lines 18-22 (EXTRACTOR_VERSION) and 30-31 (extractVersionOf) as written except the
//   leading `export ` of their first line, inside `export function build(DOC_LIMITS, sha256) { ...; return {..} }`, so
//   the DOC_LIMITS values are case params (types.ts is not loaded) and `sha256` can be the identity (the hashed text) or
//   line 24 (the Lair digest). Line 2 (the DOC_LIMITS import) is not copied.
// Case encodings (harness.rs reads the same): a text is `~` when absent (variant only: the default ''), `-` for '', else
// the hex of its UTF-8 bytes. Results: C the six PARTS texts in hex and EXTRACTOR_REVISION joined by ','; V the hex of
// EXTRACTOR_VERSION; E the hex of the hashed text, a space, the Lair sha256 hex; K `true` / `false`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const KEYS = 'pdfjs,tesseract,langData,mammoth,readExcelFile,papaparse';
if (Object.keys(m.PARTS).join(',') !== KEYS) throw new Error('PARTS keys changed: ' + Object.keys(m.PARTS));
const field = h => (h === '~' ? undefined : h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const limits = (c, o) => ({ chunkChars: Number(c), ocrPages: Number(o) });
const same = x => x;

function one(line) {
  const w = line.split(' ');
  switch (w[0]) {
    case 'C': return [...KEYS.split(',').map(k => hex(m.PARTS[k])), String(m.EXTRACTOR_REVISION)].join(',');
    case 'V': return hex(m.build(limits(w[1], w[2]), same).EXTRACTOR_VERSION);
    case 'E': {
      const [sv, kind, variant] = [field(w[1]), field(w[2]), field(w[3])];
      const args = variant === undefined ? [sv, kind] : [sv, kind, variant];
      const text = m.build(limits(w[4], w[5]), same).extractVersionOf(...args);
      const digest = m.build(limits(w[4], w[5]), m.sha256).extractVersionOf(...args);
      return hex(text) + ' ' + digest;
    }
    case 'K': return String(m.VERSION_PATTERN.test(field(w[1])));
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
