// LMAP-AF judge: runs the Lair copy (canvas.ts, svg.ts: the whole files at Lair 657ef63e, pinned and asserted by
// run.py) and the KD-1 spec copy (spec_svg.ts: ASCII trim / split) on every case; prints `<ts>|<spec>` per case.
// usage: node judge.mjs <lair copy dir> <cases.json>
// Case {p, f, a}: p = S (canvasStyleFor, a = type text), O (canvasStyleOffset, f = complete), C (svgCandidateHead),
// V (svgImage); a is hex. Lines: S/C `1`/`0`; O `N` or the offset; V `N` or `<width bits> <height bits>` (f64 hex).
import { readFileSync } from 'node:fs';
import { Buffer } from 'node:buffer';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [dir, file] = process.argv.slice(2);
const canvas = await import(pathToFileURL(join(dir, 'canvas.ts')).href);
const svg = await import(pathToFileURL(join(dir, 'svg.ts')).href);
const spec = await import(pathToFileURL(join(dir, 'spec_svg.ts')).href);

// The fixed style bytes the port takes as input (README): the TS constant must equal them.
const STYLE = readFileSync(join(dir, 'style.txt'));
if (!canvas.CANVAS_SCROLLBAR_STYLE.equals(STYLE)) throw new Error('CANVAS_SCROLLBAR_STYLE changed');
if (canvas.CANVAS_STYLE_SCAN !== 1024 || svg.SVG_LIMIT !== 1048576) throw new Error('constants changed');

function bits(x) {
  const v = new DataView(new ArrayBuffer(8));
  v.setFloat64(0, x);
  return v.getBigUint64(0).toString(16).padStart(16, '0');
}

function box(b) { return b === null ? 'N' : `${bits(b.width)} ${bits(b.height)}`; }

const out = [];
for (const cs of JSON.parse(readFileSync(file, 'utf8'))) {
  const a = Buffer.from(cs.a, 'hex');
  let ts, sp;
  if (cs.p === 'S') {
    const r = canvas.canvasStyleFor(a.toString('utf8'));
    if (r !== null && r !== canvas.CANVAS_SCROLLBAR_STYLE) throw new Error('canvasStyleFor returned other bytes');
    ts = sp = r === null ? '0' : '1';
  } else if (cs.p === 'O') {
    const r = canvas.canvasStyleOffset(new Uint8Array(a), cs.f === 1);
    ts = sp = r === null ? 'N' : String(r);
  } else if (cs.p === 'C') {
    ts = sp = svg.svgCandidateHead(a) ? '1' : '0';
  } else if (cs.p === 'V') {
    ts = box(svg.svgImage(a));
    sp = box(spec.svgImage(a));
  } else throw new Error('bad case ' + cs.p);
  out.push(`${ts}|${sp}`);
}
process.stdout.write(out.join('\n') + '\n');
