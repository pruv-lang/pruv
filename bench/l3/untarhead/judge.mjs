// LMAP-BP output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one answer line per case.
// run.py's lair copy holds (asserted line by line against the Lair checkout at 62c32494, README "Pieces"):
//   untar.ts   src/desktop/update/untar.ts lines 2-3 (a type-only import and node:path), 11-58 (constants, errors,
//              text, octal, checksumOk, inside, Body) and 64-168 (the extractTarGz state, pathOf, ensureDir, header,
//              finishBody) inside a glue function `make` that sets the loop state and hands back the two closures;
//              `t`, `mkdir` and `open` are stand-ins (no Electron, node:fs or zlib is loaded; `open` keeps the mode)
//   unpack.ts  src/desktop/update/unpack.ts lines 25-27 (hasNonAscii), 29-41 (badEntryName), 45-47 (partsOf) and
//              58-64 (frameworksRoot), the same `t` stand-in
// The stand-in `t(key, params)` returns the key, with `:<problem>` when params.problem is given, so a thrown error is
// its key (and the badEntryName reason key for packageUnsafe).
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a list is '-' or
// `k<hex>` items joined by ',', a bool 0 / 1, an error `E|<key>`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const tar = await load('untar.ts');
const unpack = await load('unpack.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const bytes = h => (h === '-' ? Buffer.alloc(0) : Buffer.from(h, 'hex'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const lst = l => (l.length === 0 ? '-' : l.map(s => 'k' + Buffer.from(s, 'utf8').toString('hex')).join(','));

function caught(f) {
  try { return f(); } catch (e) { return 'E|' + e.message; }
}

async function header(c) {
  const st = await tar.make({ badEntryName: unpack.badEntryName, topHas: c.top_has === 1, top: unhex(c.top),
    entries: c.entries, total: c.total, longName: c.long_has === 1 ? unhex(c.long) : null, zeros: c.zeros });
  try {
    await st.header(bytes(c.block));
  } catch (e) {
    return 'E|' + e.message;
  }
  const s = st.state();
  if (s.body === null && s.zeros !== c.zeros) return `Z|${s.zeros}|${s.ended ? 1 : 0}`;
  if (s.body !== null && s.body.long) return `L|${s.body.left}|${s.body.pad}`;
  if (s.dirs.length === 1) return `D|${hx(s.dirs[0])}|${hx(s.top)}|${s.entries}`;
  // a file: size 0 runs finishBody inside header (body is null, skip holds the pad, the mode went to `open`)
  const [size, pad, mode] = s.body !== null ? [s.body.left, s.body.pad, s.body.file.mode] : [0, s.skip, tar.lastMode()];
  return `F|${hx(s.files[0])}|${hx(s.top)}|${s.entries}|${s.total}|${size}|${pad}|${mode}`;
}

async function long(c) {
  const st = await tar.make({ badEntryName: unpack.badEntryName, topHas: false, top: '', entries: 0, total: 0,
    longName: null, zeros: 0 });
  st.setLong(bytes(c.body));
  await st.finishBody();
  return hx(st.state().longName);
}

function names(c) {
  const name = unhex(c.name);
  const parts = unpack.partsOf(name);
  const root = unpack.frameworksRoot(parts);
  return [String(unpack.badEntryName(name)), unpack.hasNonAscii(name) ? 1 : 0, lst(parts),
    root === null ? 0 : 1, lst(root ?? [])].join('|');
}

async function one(c) {
  switch (c.p) {
    case 'K': return [tar.BLOCK, tar.MAX_BYTES, tar.MAX_ENTRIES, tar.MAX_LONG_NAME].join('|');
    case 'T': return hx(tar.text(bytes(c.block), c.start, c.length));
    case 'O': return caught(() => String(tar.octal(bytes(c.block), c.start, c.length)));
    case 'C': return caught(() => (tar.checksumOk(bytes(c.block)) ? '1' : '0'));
    case 'H': return header(c);
    case 'B': return long(c);
    case 'N': return names(c);
    case 'P': { // a parts list given directly (frameworksRoot over parts that hold '/' or are empty)
      const parts = c.parts.map(unhex);
      const root = unpack.frameworksRoot(parts);
      return `${root === null ? 0 : 1}|${lst(root ?? [])}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) lines.push(await one(c));
process.stdout.write(lines.join('\n') + '\n');
