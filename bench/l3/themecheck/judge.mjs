import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/logic/theme-values.ts and the src/shared/theme-catalog.ts constants they read; assembled
// and sha256-checked by run.py) and prints one answer line per case. Every case is answered by the known-difference (KD)
// spec: the same lines with
//   KD-1  rgbFunctionToHex trimming and splitting on ASCII whitespace (bytes 9-13 and 32, the copied themeapply
//         parse_color grammar) instead of JS trim / \s, and
//   KD-2  themeImportName folding ASCII letters only instead of toLocaleLowerCase.
// `--count` prints how many cases JS and the spec disagree. `--rows` prints THEME_TOKENS as JSON.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bits = x => { const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const ASCII_SPACE = '[\\t\\n\\v\\f\\r ]';
const lines = javascript.split('\n');
const rgbStart = lines.findIndex(line => line.startsWith('function rgbFunctionToHex('));
const rgbEnd = lines.findIndex((line, i) => i > rgbStart && line === '}');
let swaps = 0;
const specLines = lines.map((line, i) => {
  let out = line;
  if (i > rgbStart && i < rgbEnd) {
    out = out.replace(/([\w.]+(?:\[\d\])?)\.trim\(\)/g, '__atrim($1)').replace(/\/\\s\+\//g, `/${ASCII_SPACE}+/`);
  } else if (line.includes('toLocaleLowerCase()')) {
    out = out.replace(/\.toLocaleLowerCase\(\)/g, '.replace(/[A-Z]+/g, s => s.toLowerCase())');
  }
  if (out !== line) swaps += 1;
  return out;
});
// rgbFunctionToHex: lines with value.trim(), m[1].trim(), t.trim(), head.trim().split(/\s+/), tail.trim(); themeImportName: 2.
if (swaps !== 7) throw new Error(`KD swaps matched ${swaps} lines, expected 7`);
const prelude = `const __atrim = s => s.replace(/^${ASCII_SPACE}+|${ASCII_SPACE}+$/g, '');\n`;
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(prelude + specLines.join('\n'));

if (mode === '--rows') {
  console.log(JSON.stringify(api.THEME_TOKENS.map(({ key, kind, min, max, step, minAlpha, options }) =>
    ({ key, kind, min: min ?? null, max: max ?? null, step: step ?? null, minAlpha: minAlpha ?? null, options: options ? [...options] : [] }))));
  process.exit(0);
}

const opt = value => value === null ? '~' : hex(value);
const showValue = value => typeof value === 'string' ? 'T' + hex(value) : typeof value === 'number' ? 'N' + bits(value)
  : 'F' + value.map(entry => 'local' in entry ? `L:${hex(entry.local)}` : `F:${hex(entry.file)}`).join(',');
const showCheck = checked => checked.ok ? showValue(checked.value) : 'E' + checked.code;
// A case value is JSON; `{"$undefined": 1}` stands for a missing field.
const fontFiles = ids => Object.fromEntries(ids.map(id => [id, { file: id + '.ttf' }]));

function run(a, c) {
  switch (c.op) {
    case 'I': return String(Number([a.isThemeId, a.isImageName, a.isFontName, a.isFontId][c.kind](c.value)));
    case 'N': return opt(a.cleanThemeName(c.value));
    case 'M': return hex(a.themeImportName(c.base, c.names));
    case 'G': return opt(a.rgbFunctionToHex(c.value));
    case 'C': return opt(a.normalizeColor(c.value));
    case 'P': { const out = a.coercePositionText(c.value); return out === c.value ? '~' : out; }
    case 'H': {
      const found = a.imageHeader(Uint8Array.from(Buffer.from(c.bytes, 'hex')));
      return found ? `${found.kind} ${found.width} ${found.height}` : '~';
    }
    case 'R': { const ratio = a.contrastRatio(c.fg, c.bg); return ratio === null ? '~' : bits(ratio); }
    case 'X': { const out = a.coerceNumberText(c.value, c.px); return typeof out === 'number' ? bits(out) : '~'; }
    case 'O': return `${bits(a.bgOpacityMax(c.area))} ${bits(a.roundBgOpacity(c.value))}`;
    case 'V': {
      const row = c.key ? a.THEME_TOKENS.find(r => r.key === c.key) : c.row;
      return showCheck(a.checkThemeValue(row, c.value, fontFiles(c.ids)));
    }
    case 'T': {
      const patch = Object.fromEntries(c.patch);
      const result = a.checkThemePatch(patch, fontFiles(c.ids));
      const applied = Object.entries(result.applied).map(([key, value]) => `${hex(key)}=${showValue(value)}`).join(';');
      const rejected = result.rejected.map(({ key, code }) => `${hex(key)}=${code}`).join(';');
      return `A${applied}|R${rejected}`;
    }
    case 'B': {
      const patch = {};
      for (const [field, value] of Object.entries(c.patch)) if (!(value && value.$undefined)) patch[field] = value;
      const result = a.checkBackgroundFields(patch, c.area, c.base);
      if (!result.ok) return `bad ${result.field} ${result.code}`;
      const bg = result.bg;
      return `ok ${bits(bg.opacity)} ${bg.fit} ${bg.position} ${bits(bg.blur)} ${opt(bg.image)} ${'source' in bg ? opt(bg.source) : '~'}`;
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const out = [];
let differ = 0;
for (const c of cases) {
  const answer = run(specApi, c);
  if (run(api, c) !== answer) differ += 1;
  out.push(answer);
}
console.log(out.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
