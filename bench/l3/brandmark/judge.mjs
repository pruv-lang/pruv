import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { stripTypeScriptTypes } from 'node:module';

const blocks = [
  "const same = (svg: string): EngineIcon => ({ light: toUri(svg), dark: toUri(svg) });\nconst ICONS: Record<EngineId, EngineIcon> = {\n  codex: { light: toUri(CODEX_MONO_SVG), dark: toUri(CODEX_MONO_LIGHT_SVG) },\n  claude: same(CLAUDE_SVG),\n  grok: { light: toUri(GROK_SVG), dark: toUri(GROK_LIGHT_SVG) },\n  kiro: same(KIRO_SVG),\n  opencode: { light: toUri(OPENCODE_LIGHT_SVG), dark: toUri(OPENCODE_DARK_SVG) },\n  agy: same(ANTIGRAVITY_SVG),\n  qwen: same(QWEN_SVG),\n  gemini: same(GEMINI_SVG),\n  copilot: { light: toUri(COPILOT_SVG), dark: toUri(COPILOT_LIGHT_SVG) },\n  cursor: { light: toUri(CURSOR_SVG), dark: toUri(CURSOR_LIGHT_SVG) },\n};",
  "const letterMark = (letter: string) => `<circle cx=\"12\" cy=\"12\" r=\"10\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\"/><text x=\"12\" y=\"16\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"currentColor\">${letter}</text>`;",
  "const GEMINI_MARK = letterMark('G');\n\nconst iconImg = (uri: string, size: number, themeClass = '') =>\n  `<img class=\"lair-engine-icon${themeClass}\" src=\"${uri}\" width=\"${size}\" height=\"${size}\" alt=\"\" aria-hidden=\"true\" draggable=\"false\">`;",
  "export function engineBrand(engine: EngineId, size = 13): string {\n  const icon = ICONS[engine as keyof typeof ICONS];\n  if (!icon) return `<svg viewBox=\"0 0 24 24\" fill=\"currentColor\" fill-rule=\"evenodd\" width=\"${size}\" height=\"${size}\" aria-hidden=\"true\" focusable=\"false\">${GEMINI_MARK}</svg>`;\n  if (icon.light === icon.dark) return iconImg(icon.light, size);\n  return iconImg(icon.light, size, ' is-light-only') + iconImg(icon.dark, size, ' is-dark-only');\n}",
  "export function engineMarkColor(engine: EngineId): string {\n  return engine === 'codex' ? 'var(--brand-codex)' : `var(--engine-${engine})`;\n}",
  "export function engineLabelHtml(engine: EngineId, label: string, size = 13): string {\n  return `<span class=\"sp-engine-mark\" style=\"color: ${engineMarkColor(engine)}\" aria-hidden=\"true\">${engineBrand(engine, size)}</span><span class=\"sp-engine-name\">${label}</span>`;\n}",
];
const [source, casesPath] = process.argv.slice(2);
const lines = fs.readFileSync(source, 'utf8').split(/\r?\n/);
for (const block of blocks) {
  const exact = block.split('\n');
  const hits = lines.filter((_, i) => exact.every((line, j) => line === lines[i + j]));
  assert.equal(hits.length, 1, block.split('\n')[0]);
}
const original = blocks.join('\n');
const iconLookup = 'ICONS[engine as keyof typeof ICONS]';
assert.equal(original.split(iconLookup).length, 2);
const corrected = original.replace(iconLookup,
  `Object.hasOwn(ICONS, engine) ? ${iconLookup} : undefined`);
const constants = [...new Set(original.match(/\b[A-Z_]+_SVG\b/g))];
function oracle(sourceText) {
  const stripped = stripTypeScriptTypes(sourceText.replace(/^export /gm, ''), { mode: 'strip' });
  return vm.runInNewContext(`const toUri = svg => "fake:" + svg;
    ${constants.map(name => `const ${name} = "${name}";`).join('\n')}
    ${stripped}
    ({ ICONS, engineBrand, engineMarkColor, engineLabelHtml })`);
}
const ts = oracle(original);
const spec = oracle(corrected);
const ids = Object.keys(ts.ICONS);
const hex = s => Buffer.from(s, 'utf8').toString('hex');

function row(oracle, [engine, light, dark, label, size]) {
  const id = ids.indexOf(engine);
  if (id >= 0) oracle.ICONS[engine] = { light, dark };
  return [
    String(id),
    hex(oracle.engineBrand(engine, size)),
    hex(oracle.engineMarkColor(engine)),
    hex(oracle.engineLabelHtml(engine, label, size)),
  ];
}

let knownDifferences = 0;
for (const input of JSON.parse(fs.readFileSync(casesPath, 'utf8'))) {
  const actual = row(ts, input);
  const expected = row(spec, input);
  const inherited = input[0] in ts.ICONS && !Object.hasOwn(ts.ICONS, input[0]);
  if (inherited) {
    assert.notEqual(actual[1], expected[1]);
    assert.notEqual(actual[3], expected[3]);
    assert.equal(actual[0], expected[0]);
    assert.equal(actual[2], expected[2]);
    knownDifferences++;
  } else {
    assert.deepEqual(actual, expected);
  }
  console.log(expected.join('\t'));
}
console.error(`Source: ${blocks.length} verbatim blocks at 8bd72631; KD-1: ${knownDifferences} cases judged by own-key spec`);
