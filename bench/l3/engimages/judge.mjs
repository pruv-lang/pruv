// LMAP-EI output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds a stub (not Lair lines: types, engineText / clipNotice with marker texts, a fake
// `open` and a fake `Buffer` that carry byte counts instead of bytes) and then the exact Lair lines (asserted line by
// line against 654d6c67, README "Pieces"): src/backend/engine-images.ts l8-104. Node strips the types and runs the
// lines as written. Engine codes (harness.rs uses the same): 0 agy, 1 claude, 2 codex, 3 kiro, 4 opencode, 5 qwen,
// 6 grok, 7 cursor, 8 gemini. Texts are `-` for '' else the hex of their UTF-8 bytes. Cases:
// `F e`                                  -> maxBytes/maxTotal/maxCount/byPath/sureVision (-1 / 0 when absent)
// `I e name`                             -> takesImage skipsOcr mimeCode (0 none, 1 png, 2 jpeg, 3 webp, 4 gif)
// `P e n [name size copy stat avail]*`   -> acpImageBlocks: `index:mime:bytes` per block, `,` between (copy -1: no
//                                           copy, else the copy's length; a file stats `stat` and holds `avail` bytes,
//                                           avail -1: open throws)
// `Q e n [name size]*`                   -> acpImageBlocks with a copy of length `size` for every attachment: indices
// `N clips n [name path mode ai]*`       -> attachmentNotice (mode 0 reference, 1 copy; ai 1: origin 'ai'), hex
// The spec column is the TS column: KD-1..KD-3 are host domain, no case feeds them.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join, extname } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const ENGINES = ['agy', 'claude', 'codex', 'kiro', 'opencode', 'qwen', 'grok', 'cursor', 'gemini'];
const MIME = { 'image/png': 1, 'image/jpeg': 2, 'image/webp': 3, 'image/gif': 4 };
const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const engine = w => ENGINES[Number(w)];

async function one(line) {
  const w = line.split(' ');
  const e = engine(w[1]);
  let t;
  if (w[0] === 'F') {
    const l = m.ENGINE_IMAGE_INPUT[e];
    t = [l?.maxBytes ?? -1, l?.maxTotal ?? -1, l?.maxCount ?? -1, l?.byPath ? 1 : 0, l?.sureVision ? 1 : 0].join('/');
  } else if (w[0] === 'I') {
    const name = text(w[2]);
    const type = m.ENGINE_IMAGE_INPUT[e]?.types[extname(name).toLowerCase()];
    t = `${m.takesImage(e, name) ? 1 : 0}${m.skipsOcr(e, name) ? 1 : 0}${type ? MIME[type] : 0}`;
  } else if (w[0] === 'P' || w[0] === 'Q') {
    const n = Number(w[2]);
    const k = w[0] === 'P' ? 5 : 2;
    const atts = [];
    const copies = new Map();
    for (let i = 0; i < n; i++) {
      const [name, size, copy, stat, avail] = w.slice(3 + k * i, 3 + k * i + k);
      atts.push({ id: `a${i}`, name: text(name), size: Number(size), path: `fake:${i}:${stat ?? 0}:${avail ?? 0}` });
      const len = w[0] === 'Q' ? Number(size) : Number(copy);
      if (len >= 0) copies.set(`a${i}`, { length: len, toString: () => `${i}:${len}` });
    }
    if (3 + k * n !== w.length) throw new Error('bad case');
    const blocks = await m.acpImageBlocks(e, atts, undefined, copies);
    t = blocks.map(b => w[0] === 'Q' ? b.data.split(':')[0] : `${b.data.split(':')[0]}:${MIME[b.mimeType]}:${b.data.split(':')[1]}`).join(',') || '-';
  } else if (w[0] === 'N') {
    globalThis.__clips = text(w[1]);
    const n = Number(w[2]);
    const atts = [];
    for (let i = 0; i < n; i++) {
      const [name, path, mode, ai] = w.slice(3 + 4 * i, 7 + 4 * i);
      const a = { id: `a${i}`, name: text(name), path: text(path), mode: mode === '1' ? 'copy' : 'reference', size: 1 };
      if (ai === '1') a.origin = 'ai';
      atts.push(a);
    }
    if (3 + 4 * n !== w.length) throw new Error('bad case');
    t = hex(m.attachmentNotice(atts, 'en'));
  } else {
    throw new Error('bad case ' + line);
  }
  return `${t}|${t}`;
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
const out = [];
for (const line of cases) out.push(await one(line));
process.stdout.write(out.join('\n') + '\n');
