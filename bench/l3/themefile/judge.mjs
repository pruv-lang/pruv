import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { pathToFileURL } from 'node:url';

// Runs the exact Lair files (src/logic/theme-values.ts parseThemeFile and every module it imports, whole and
// sha256-checked by run.py) on each case's file bytes, read the way the Lair host reads them (UTF-8 text, JSON.parse,
// a throw is load-failed), and prints one answer line per case. Every case is answered by the known-difference (KD) spec:
//   KD-1  bytes that are not valid UTF-8 are load-failed (the host's readFile turns them into U+FFFD and parses on;
//         the ports read bytes and refuse them),
//   KD-2  nesting deeper than 128 arrays / objects is load-failed (pkgs/parse stops there; the hand checks the same depth),
//   KD-3  family / style / license / source `.slice(0, cap)` that ends on the high half of a surrogate pair drops that
//         half (the ports cut whole chars on UTF-8; JS keeps a lone surrogate),
//   KD-4  a local font name is checked with FONT_LOCAL = /^[A-Za-z0-9 _.-]+$/ and no NFC (the ports have no Unicode
//         letter table: a code point past ASCII that is not a JS space is refused). run.py writes that variant of
//         theme-values.ts next to the exact one (two one-line replacements, both checked).
// Lone surrogate escapes (`"\ud800"`) are not generated: JS keeps them, pkgs/jstr makes U+FFFD, serde_json refuses.
// `--count` prints on stderr how many cases JS and the spec disagree; `--tokens` prints the THEME_TOKENS keys and kinds.
const [root, data, mode] = process.argv.slice(2);

// node runs the TypeScript with its types stripped; the relative imports point at the stripped .mjs copies.
function load(entry) {
  const done = new Set();
  const visit = path => {
    if (done.has(path)) return;
    done.add(path);
    let text = stripTypeScriptTypes(readFileSync(path, 'utf8'), { mode: 'strip' });
    text = text.replace(/from '(\.{1,2}\/[^']+)'/g, (_, spec) => {
      visit(join(dirname(path), spec + '.ts'));
      return `from '${spec}.mjs'`;
    });
    const out = path.replace(/\.ts$/, '.mjs');
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, text);
  };
  visit(entry);
  return import(pathToFileURL(entry.replace(/\.ts$/, '.mjs')).href);
}
const exact = await load(join(root, 'exact/src/logic/theme-values.ts'));
if (mode === '--tokens') {
  // `key kind scheme` per THEME_TOKENS row, for the smoke document (harness.rs).
  const catalog = await import(pathToFileURL(join(root, 'exact/src/shared/theme-catalog.mjs')).href);
  console.log(catalog.THEME_TOKENS.map(row => `${row.key} ${row.kind} ${row.scheme}`).join('\n'));
  process.exit(0);
}
const known = await load(join(root, 'spec/src/logic/theme-values.ts'));

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bits = x => { const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };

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

const whole = (text, spec) => (spec && /[\ud800-\udbff]$/.test(text) ? text.slice(0, -1) : text);
const value = v => (typeof v === 'string' ? `t:${hex(v)}` : typeof v === 'number' ? `n:${bits(v)}`
  : `f:${v.map(e => ('local' in e ? `l.${hex(e.local)}` : `f.${e.file}`)).join('+')}`);
const map = m => Object.entries(m).map(([k, v]) => `${hex(k)}=${value(v)}`).join(';') || '-';
const video = v => v ? [hex(v.file), hex(v.name), String(v.bytes)].join('/') : '~';
const background = ([area, b]) => [area, b.image ?? '~', bits(b.opacity), b.fit, b.position, bits(b.blur),
  b.range ? `${String(b.range[0])}-${String(b.range[1])}` : '~', b.source ?? '~', video(b.video)].join(',');
const font = ([id, f], spec) => [id, f.file, hex(whole(f.family, spec)), bits(f.weight), hex(whole(f.style, spec)), hex(whole(f.license, spec)),
  hex(whole(f.source, spec)), !('notice' in f) ? '!' : f.notice === null ? '~' : f.notice].join(',');
const icons = i => (i ? `${i.file},${String(i.count)},${i.sources.map(s => [s.license, s.source === undefined ? '~' : hex(s.source), s.notice ?? '~'].join('/')).join('+')}` : '~');
const scene = s => s ? [hex(s.entry), s.layer,
  s.files.map(f => [hex(f.path), hex(f.file), String(f.bytes)].join('/')).join('+')].join(',') : '~';

function show(out, spec) {
  if (out.status !== 'ok') return out.status;
  const t = out.value;
  return ['ok', t.id, hex(t.name), bits(t.revision), hex(t.updatedAt), map(t.values), map(t.light), map(t.dark),
    Object.entries(t.backgrounds).map(background).join(';') || '-', Object.entries(t.fonts).map(row => font(row, spec)).join(';') || '-',
    icons(t.icons), scene(t.scene), hex(out.warnings.join('\n'))].join(' ');
}

function run(bytes, expected, spec) {
  if (spec) {
    try { new TextDecoder('utf-8', { fatal: true }).decode(bytes); } catch { return 'load-failed'; }
  }
  const text = Buffer.from(bytes).toString('utf8');
  if (spec && depth(text) > 128) return 'load-failed';
  let raw;
  try { raw = JSON.parse(text); } catch { return 'load-failed'; }
  return show((spec ? known : exact).parseThemeFile(raw, expected || undefined), spec);
}

let differs = 0;
const lines = [];
for (const c of JSON.parse(readFileSync(data, 'utf8'))) {
  const bytes = Buffer.from(c.hex, 'hex');
  const spec = run(bytes, c.expected, true);
  if (run(bytes, c.expected, false) !== spec) differs += 1;
  lines.push(spec);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`${differs} KD`);
