// LMAP-ACQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` is lines 1-14 and 18-33 of src/shared/file-types.ts at dc75b4738 (30 lines) as written,
// asserted by number and sha256 (README "Pieces"); it imports nothing. Every case is also run through the spec judge below (README
// "Known differences"): KD-1 a key inherited from Object.prototype (`constructor`, `__proto__`) gives a non-string
// kind in the TS, the spec gives 'other'; KD-2 the TS lower case is Unicode, the spec (and the port) lowers ASCII only.
// When the TS and the spec differ the line is `<spec>\t<KD id>`; run.py counts the tags and compares the spec value.
// A difference the KD rules do not explain prints `TS!<ts>` so it can never match. Inputs must be NFC (LG-19: the host
// normalizes before the port), the judge asserts it.
// Case encodings (harness.rs reads the same): a text is the hex of its UTF-8 bytes ('-' when empty).
//   E name -> hex of fileExt; K name -> the kind text; Q value -> hex of normalizeQuery; M name query -> 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const nonAscii = s => /[^\x00-\x7f]/.test(s);

// the spec: ASCII lower case (KD-2) and own table keys only (KD-1)
const lowerAscii = s => s.replace(/[A-Z]/g, c => String.fromCharCode(c.charCodeAt(0) + 32));
const specExt = name => lowerAscii(name.split('.').pop());
function specKind(name) {
  const ext = specExt(name);
  if (nonAscii(ext)) return 'other'; // every table key is ASCII
  const r = m.fileKind(ext); // a lower-case ASCII ext without '.' is its own fileExt
  return typeof r === 'string' ? r : 'other';
}
const specMatch = (name, query) => !query || lowerAscii(name).includes(lowerAscii(query));

function judged(ts, spec, texts) {
  if (ts === spec) return String(spec);
  if (typeof ts !== 'string' && typeof ts !== 'boolean') return `${spec}\tKD-1`;
  if (texts.some(nonAscii)) return `${spec}\tKD-2`;
  return `TS!${ts}`;
}

function one(line) {
  const w = line.split(' ');
  const t = w.slice(1).map(unhex);
  for (const s of t) if (s.normalize('NFC') !== s) throw new Error('not NFC: ' + line);
  switch (w[0]) {
    case 'E': { const r = judged(m.fileExt(t[0]), specExt(t[0]), t); return r.startsWith('TS!') ? r : hexed(r); }
    case 'K': return judged(m.fileKind(t[0]), specKind(t[0]), t);
    case 'Q': { const r = judged(m.normalizeQuery(t[0]), lowerAscii(t[0]), t); return r.startsWith('TS!') ? r : hexed(r); }
    case 'M': {
      const r = judged(m.matchesFileName(t[0], t[1]), specMatch(t[0], t[1]), t);
      return r.replace(/^true/, '1').replace(/^false/, '0');
    }
    default: throw new Error('bad case ' + line);
  }
}
function hexed(r) {
  const [v, tag] = r.split('\t');
  return hex(v) + (tag ? '\t' + tag : '');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
