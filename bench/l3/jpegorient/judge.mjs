// LMAP-AL output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds image.ts: the exact source lines of IMAGE_LONG_SIDE, isJpeg, orientationFromTiff,
// readOrientation, boxShrink and applyOrientation of src/documents/image-shrink.ts at 657ef63e (asserted line by
// line), plus one export line, so the jpeg-js import is not loaded. Node strips the types and runs them as written.
// The spec column equals the TS column except for the `R` cells, which check the port's integer forms against the TS
// float forms: `Math.round(r / n)` vs (2r + n) / (2n) and `Math.floor(a * b / c)` vs the integer quotient (BigInt).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'image.ts')).href);

const bytes = h => new Uint8Array(Buffer.from(h, 'hex'));

// The deterministic pixel source shared with harness.rs (xorshift32 and five fill patterns).
function pixels(w, h, pat, seed) {
  const out = new Uint8Array(w * h * 4);
  let s = seed >>> 0 || 1;
  const next = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s; };
  for (let i = 0; i < w * h; i += 1) {
    const x = i % w;
    const y = (i - x) / w;
    for (let c = 0; c < 4; c += 1) {
      let v;
      if (pat === 0) v = next() & 255;
      else if (pat === 1) v = 255;
      else if (pat === 2) v = 0;
      else if (pat === 3) v = c === 3 ? 255 : ((x + y) & 1) * 255;
      else if (pat === 4) v = 127 + (next() & 1);
      else v = (i * 7 + c * 31) & 255;
      out[i * 4 + c] = v;
    }
  }
  return out;
}

// FNV-1a 32 of a byte array, with its length.
function digest(b) {
  let h = 0x811c9dc5;
  for (let i = 0; i < b.length; i += 1) h = Math.imul(h ^ b[i], 16777619) >>> 0;
  return `${b.length} ${h.toString(16)}`;
}

function answer(c) {
  if (c.p === 'C') return String(m.IMAGE_LONG_SIDE);
  if (c.p === 'J') return m.isJpeg(bytes(c.b)) ? '1' : '0';
  if (c.p === 'O') return String(m.readOrientation(bytes(c.b)));
  if (c.p === 'T') return String(m.orientationFromTiff(bytes(c.b), c.tiff, c.end));
  if (c.p === 'B') return digest(m.boxShrink(pixels(c.w, c.h, c.pat, c.seed), c.w, c.h, c.ow, c.oh));
  if (c.p === 'A') {
    const r = m.applyOrientation(new Uint8ClampedArray(pixels(c.w, c.h, c.pat, c.seed).buffer), c.w, c.h, c.o);
    return `${r.width} ${r.height} ${digest(r.data)}`;
  }
  throw new Error(`bad case ${c.p}`);
}

const lines = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'R') {
    // round: r, n integers (r >= 0, n >= 1); floor: a * b / c of non-negative integers (c >= 1)
    if (c.k === 'round') {
      const [r, n] = [BigInt(c.a), BigInt(c.b)];
      lines.push(`${Math.round(c.a / c.b)}|${(2n * r + n) / (2n * n)}`);
    } else {
      lines.push(`${Math.floor(c.a * c.b / c.c)}|${(BigInt(c.a) * BigInt(c.b)) / BigInt(c.c)}`);
    }
    continue;
  }
  const t = answer(c);
  lines.push(`${t}|${t}`);
}
process.stdout.write(lines.join('\n') + '\n');
