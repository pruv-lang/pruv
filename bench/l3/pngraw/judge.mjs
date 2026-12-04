// LMAP-CO output judge.
//   node judge.mjs judge <lair copy dir> <cases.json>  -> one `<ts>|<spec>` line per case on stdout
//   node judge.mjs deflate <hex lines file>           -> one hex line per input line: deflateSync(raw, { level: 1 })
// run.py's lair copy holds png.ts: src/documents/png.ts at f5eacd9d (the whole file, sha256 pinned in run.py) plus one
// `export { chunk };` line. Node strips the types and runs it as written, node:zlib included.
// The spec column equals the TS column except for the `R` cells, which check the port's integer forms against the TS
// float forms (BigInt): the thinning step and the alpha mix.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { deflateSync } from 'node:zlib';

const [mode, a, b] = process.argv.slice(2);

if (mode === 'deflate') {
  const out = [];
  for (const line of readFileSync(a, 'utf8').split('\n')) {
    if (line === '') continue;
    out.push(deflateSync(Buffer.from(line === '-' ? '' : line, 'hex'), { level: 1 }).toString('hex'));
  }
  process.stdout.write(out.join('\n') + '\n');
} else {

const m = await import(pathToFileURL(join(a, 'png.ts')).href);
const hex = h => Buffer.from(h === '-' ? '' : h, 'hex');

// The smallest s >= 1 with s * s * m >= n (BigInt), the port's step.
function smallestStep(n, mx) {
  if (n <= mx) return 1n;
  let lo = 0n, hi = 1n;
  while (hi * hi * mx < n) hi *= 2n;
  while (hi - lo > 1n) {
    const mid = (lo + hi) / 2n;
    if (mid * mid * mx >= n) hi = mid; else lo = mid;
  }
  return hi;
}

function answer(c) {
  if (c.p === 'P') {
    const png = m.encodePng({ width: c.w, height: c.h, kind: c.kind, data: new Uint8Array(hex(c.data)) }, c.max);
    return png === null ? 'null' : png.toString('hex');
  }
  if (c.p === 'S') {
    // big sizes, empty data: only the IHDR chunk (bytes 8..33) or null
    const png = m.encodePng({ width: c.w, height: c.h, kind: c.kind, data: new Uint8Array(0) }, c.max);
    return png === null ? 'null' : png.subarray(8, 33).toString('hex');
  }
  if (c.p === 'K') return m.chunk(c.tag, hex(c.body)).toString('hex');
  throw new Error(`bad case ${c.p}`);
}

const lines = [];
for (const c of JSON.parse(readFileSync(b, 'utf8'))) {
  if (c.p === 'R' && c.k === 'step') {
    const n = c.w * c.h;
    const ts = n > c.max ? Math.ceil(Math.sqrt(n / c.max)) : 1;
    lines.push(`${ts}|${smallestStep(BigInt(c.w) * BigInt(c.h), BigInt(c.max))}`);
    continue;
  }
  if (c.p === 'R' && c.k === 'mix') {
    // every (d, a): TS Math.round(d * alpha + 255 * (1 - alpha)) vs (2 (d a + 255 (255 - a)) + 255) / 510
    let diff = 0;
    for (let d = 0; d < 256; d += 1) {
      for (let al = 0; al < 256; al += 1) {
        const alpha = al / 255;
        const ts = Math.round(d * alpha + 255 * (1 - alpha));
        const spec = Math.floor((2 * (d * al + 255 * (255 - al)) + 255) / 510);
        if (ts !== spec) diff += 1;
      }
    }
    lines.push(`0|${diff}`);
    continue;
  }
  const t = answer(c);
  lines.push(`${t}|${t}`);
}
process.stdout.write(lines.join('\n') + '\n');
}
