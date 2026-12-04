// LMAP-BT output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds filter.mts (the exact source lines at e148099a, asserted by number and hash:
// src/shared/automation-frame.ts 5-6 and src/backend/automation/filter.ts 3-57) and filter.spec.mts (the same lines with
// the port's rule, README KD-1). Node strips the types and runs the lines as written. Case lines: harness.rs `case`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('filter.mts');
const spec = await load('filter.spec.mts');

// thumb `seed.aseed.len.m.d.e` (harness.rs thumb): RGB bytes h(seed, i) & 0x7f, alpha h(aseed, i); the first m RGB
// channels get +d and channel m gets +e. `-` is no bytes.
function h(s, i) {
  let x = (Math.imul(s, 0x9E3779B1) + Math.imul(i, 0x85EBCA77)) >>> 0;
  x = (x ^ (x >>> 15)) >>> 0;
  x = Math.imul(x, 0x2C1B3C6D) >>> 0;
  x = (x ^ (x >>> 12)) >>> 0;
  return x & 0xff;
}
function thumb(w) {
  if (w === '-') return Buffer.alloc(0);
  const [seed, aseed, len, m, d, e] = w.split('.').map(Number);
  const out = Buffer.alloc(len);
  let j = 0;
  for (let i = 0; i < len; i++) {
    if (i % 4 === 3) { out[i] = h(aseed, i); continue; }
    out[i] = (h(seed, i) & 0x7f) + (j < m ? d : j === m ? e : 0);
    j++;
  }
  return out;
}
const text = w => w === '-' ? '' : Buffer.from(w, 'hex').toString('utf8');
const bits = x => { const b = Buffer.alloc(8); b.writeDoubleBE(x); return b.toString('hex'); };
const unbits = s => Buffer.from(s, 'hex').readDoubleBE(0);
const b = x => x ? '1' : '0';
const VALUE = { in: 0, out: 1, armed: 2 };
const RESULT = { capture: 0, excluded: 1, no: 2 };
const REASON = { match: 0, excluded: 1, scene: 2, text: 3, unobservable: 4 };
const code = (t, v) => { if (!Object.hasOwn(t, v)) throw new Error('unmapped ' + v); return String(t[v]); };
const num = v => v === undefined ? '0 0' : `1 ${v}`;   // NaN / Infinity stay visible (KD-1)
const framesIn = w => w === 'N' ? NaN : w === 'I' ? Infinity : w === 'J' ? -Infinity : Number(w);

let sampleNo = 0;
const sample = (bytes, textHash, t) => ({ id: `s${sampleNo++}`, thumb: bytes.toString('base64'), textHash, text: t });

function one(m, w) {
  switch (w[0]) {
    case 'V': return bits(m.similarity(thumb(w[1]), thumb(w[2])));
    case 'T': {
      // T bytes textHash sampleText sampleTextHas sceneHas scene n [thumb hash]*n sceneSet threshold watchText
      let i = 1;
      const bytes = thumb(w[i++]), textHash = text(w[i++]), st = text(w[i++]), stHas = w[i++] === '1';
      const sceneHas = w[i++] === '1', sceneThumb = thumb(w[i++]);
      const n = Number(w[i++]);
      const excluded = [];
      for (let k = 0; k < n; k++) { const t = thumb(w[i++]); excluded.push(sample(t, text(w[i++]), 'x')); }
      const sceneSet = w[i++] === '1', threshold = unbits(w[i++]), watchText = text(w[i++]);
      const watch = { source: 'tab', text: watchText || undefined, sceneSampleId: sceneSet ? 'scene-id' : undefined, threshold };
      const r = m.testSample(watch, sample(bytes, textHash, stHas ? st : undefined),
        sceneHas ? sample(sceneThumb, 'scene-hash', 'scene') : undefined, excluded);
      return `${code(RESULT, r.result)} ${code(REASON, r.reason)} ${bits(r.similarity)}`;
    }
    case 'F': {
      // F value sinceHas since outside failures framesHas frames unobs(0|1|U) valid framesIn matches now mode holdBits holdMs
      const prev = { value: ['in', 'out', 'armed'][Number(w[1])], outside: Number(w[4]), failures: Number(w[5]) };
      if (w[2] === '1') prev.since = Number(w[3]);
      if (w[6] === '1') prev.frames = Number(w[7]);
      if (w[8] !== 'U') prev.unobservable = w[8] === '1';
      const input = { valid: w[9] === '1', matches: w[11] === '1', now: Number(w[12]) };
      if (w[10] !== 'U') input.frames = framesIn(w[10]);
      const watch = { mode: w[13] === '1' ? 'each' : 'first', holdSeconds: unbits(w[14]) };
      const before = JSON.stringify(prev);
      const r = m.filterFrame(prev, input, watch);
      if (JSON.stringify(prev) !== before) throw new Error('previous changed');
      const s = r.state;
      return `${code(VALUE, s.value)} ${num(s.since)} ${s.outside} ${s.failures} ${num(s.frames)} ${b(s.unobservable === true)} ${b(r.capture)}`;
    }
    default: throw new Error('bad case ' + w[0]);
  }
}

const out = [];
for (const line of readFileSync(casesPath, 'utf8').split('\n')) {
  if (!line) continue;
  const w = line.split(' ');
  out.push(`${one(ts, w)}\t${one(spec, w)}\n`);
}
process.stdout.write(out.join(''));
