import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/logic/theme-values.ts parseThemeState / parseTargetsFile and what they call, the
// src/shared/theme-catalog.ts constants they read; assembled and sha256-checked by run.py) on each case's file bytes,
// read the way the Lair host reads them (UTF-8 text, JSON.parse, a throw is load-failed), and prints one answer line
// per case. Every case is answered by the known-difference (KD) spec:
//   KD-1  bytes that are not valid UTF-8 are load-failed (the host's readFile turns them into U+FFFD and parses on;
//         the ports read bytes and refuse them),
//   KD-2  nesting deeper than 128 arrays / objects is load-failed (pkgs/parse stops there; the hand checks the same depth before serde_json),
//   KD-3  seenAt.slice(0, 40) that ends on the high half of a surrogate pair drops that half (the ports cut whole
//         chars on UTF-8; JS keeps a lone surrogate).
// Lone surrogate escapes (`"\ud800"`) are not generated: JS keeps them, pkgs/jstr makes U+FFFD, serde_json refuses.
// `--count` prints on stderr how many cases JS and the spec disagree.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bits = x => { const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };
const api = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' })).toString('base64'));

function depth(text) {
  let level = 0, top = 0, inString = false;
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    if (inString) { if (c === '\\') i += 1; else if (c === '"') inString = false; continue; }
    if (c === '"') inString = true;
    else if (c === '[' || c === '{') { level += 1; top = Math.max(top, level); }
    else if (c === ']' || c === '}') level -= 1;
  }
  return top;
}

const wholeSeen = text => /[\ud800-\udbff]$/.test(text) ? text.slice(0, -1) : text;
const item = (it, spec) => [it.host, it.kind, it.id, it.bg.image, bits(it.bg.opacity), it.bg.fit, it.bg.position, bits(it.bg.blur),
  it.bg.range ? `${String(it.bg.range[0])}-${String(it.bg.range[1])}` : '~', it.bg.source ?? '~', hex(spec ? wholeSeen(it.seenAt) : it.seenAt)].join(',');

function show(op, out, spec) {
  if (out.status !== 'ok') return out.status;
  const warnings = out.warnings.join(',') || '-';
  if (op === 'S') return `ok ${out.value.active ?? '~'} ${out.value.order.join(',') || '-'} ${warnings}`;
  return `ok ${bits(out.value.revision)} ${out.value.items.map(it => item(it, spec)).join(';') || '-'} ${warnings}`;
}

function run(op, bytes, spec) {
  if (spec) {
    try { new TextDecoder('utf-8', { fatal: true }).decode(bytes); } catch { return 'load-failed'; }
  }
  const text = Buffer.from(bytes).toString('utf8');
  if (spec && depth(text) > 128) return 'load-failed';
  let raw;
  try { raw = JSON.parse(text); } catch { return 'load-failed'; }
  return show(op, op === 'S' ? api.parseThemeState(raw) : api.parseTargetsFile(raw), spec);
}

let differs = 0;
const lines = [];
for (const c of JSON.parse(readFileSync(data, 'utf8'))) {
  const bytes = Buffer.from(c.hex, 'hex');
  const spec = run(c.op, bytes, true);
  if (run(c.op, bytes, false) !== spec) differs += 1;
  lines.push(spec);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`${differs} KD`);
