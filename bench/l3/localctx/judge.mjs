// Oracle for bench/l3/localctx: runs Lair dc75b4738's own lines of src/backend/local-context.ts and
// src/shared/engine-model.ts. run.py passes the line ranges (checked there by sha256); nothing of Lair is kept here.
// Judged: LOCAL_COMPACT_RATIO, ENGINE_BASE_LOAD_TOKENS, LIGHT_DISALLOWED_CLAUDE_TOOLS, LocalLimits, localLimits,
// engineCompactAt, baseLoadTokens, contextRoom, compactPercentOf, claudeDeclaredContext, lightBashOutputChars,
// contextFits, recommendedContext, contextTooTight, contextWarnOf, claudeToolOutputTokens, ollamaShowContexts,
// localCompactTokens, localLightRun, lightAppTools; LOCAL_CONTEXT_WARN_TOKENS, LocalModelWarn.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, scratch, seed, random, rangesPath] = process.argv.slice(2);
const chunks = {};
for (const [path, first, last] of JSON.parse(readFileSync(rangesPath, 'utf8'))) {
  const lines = readFileSync(join(copy, path), 'utf8').split('\n');
  (chunks[path] ??= []).push(lines.slice(first - 1, last).join('\n'));
}
const slice = join(scratch, 'local-context-oracle.ts');
writeFileSync(slice, [
  ...chunks['src/shared/engine-model.ts'],
  ...chunks['src/backend/local-context.ts'],
  'const linkContext = (link: ProviderLink) => link.context;',
  'export { lightContext, toolBurst, lightCompactAt, positive, runningContext };',
  'export const constants = [OUTPUT_CAP, ENGINE_BASE_LOAD_TOKENS, MIN_ROOM_TOKENS, CLAUDE_OUTPUT_RESERVE_CAP, CLAUDE_COMPACT_BUFFER, FULL_BASE_LOAD_TOKENS, LIGHT_BASE_LOAD_TOKENS, LOCAL_CONTEXT_WARN_TOKENS, Number.MAX_SAFE_INTEGER];',
].join('\n'));
const lair = await import(pathToFileURL(slice));
const cases = [];
let fixed = false;
const add = (input, expected, difference) => cases.push({
  input, expected: [].concat(expected).map(x => typeof x === 'boolean' ? Number(x) : x).join(','), difference,
  fixed: fixed || undefined,
});
const hex = s => Buffer.from(s).toString('hex') || '-';
const engines = [undefined, 'claude', 'codex', 'grok'];
const code = x => [undefined, 'context-unknown', 'context-tight', 'context-small'].indexOf(x);
const limit = 2 ** 48;
let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state;
}
function derived(c) {
  const { compact, output, compactPercent } = lair.localLimits(c);
  const declared = lair.claudeDeclaredContext(c);
  const local = { config: { kind: 'local' }, context: c };
  const remote = { config: { kind: 'remote' }, context: c };
  add(`context ${c}`, [
    compact, output, compactPercent, lair.lightContext(c), lair.toolBurst(c), lair.lightCompactAt(c),
    lair.baseLoadTokens(c), c ? lair.compactPercentOf(c) : 'skip',
    declared !== undefined, declared ?? -1, lair.lightBashOutputChars(c),
    lair.contextTooTight(c), lair.claudeToolOutputTokens(c),
    lair.localCompactTokens(12345, local), lair.localCompactTokens(-10000, local),
    lair.localCompactTokens(12345, remote), lair.localLightRun(local), lair.localLightRun(remote),
    ...engines.flatMap(e => [
      lair.engineCompactAt(e, c), lair.contextRoom(e, c), lair.contextFits(e, c),
      code(lair.contextWarnOf(c, e)), code(lair.contextWarnOf(undefined, e)),
    ]),
  ]);
}
add('constants', lair.constants);
add('recommended', engines.map(lair.recommendedContext));
assert.equal(lair.compactPercentOf(0), -Infinity); // KD-1: outside the entry domain.
for (let c = 0; c <= 45000; c++) derived(c);
for (const point of [44616, 65536, 112000, 160000, 200000, 256000, 1048576, limit]) {
  for (let delta = -20; delta <= 20; delta++) {
    if (point + delta <= limit) derived(point + delta);
  }
}
for (let i = 0; i < Number(random); i++) derived((next() & 0xffff) * 2 ** 32 + next());

function parameters(s, spec) {
  const oracle = lair.ollamaShowContexts({ parameters: s }).set ?? -1;
  if (spec !== undefined) assert.notEqual(oracle, spec);
  add(`parameters ${hex(s)}`, spec ?? oracle,
      spec === undefined ? undefined : { id: 'KD-2', lair: oracle });
}
for (const s of [
  '', 'num_ctx', 'num_ctx 1', 'num_ctx 0\nnum_ctx 1', 'num_ctx 00000000000001',
  'num_ctx 9007199254740991', 'num_ctx 9007199254740992\nnum_ctx 1',
  'num_ctx 123456789012345678901234567890', 'num_ctx 0x20', 'num_ctx -1',
  'xnum_ctx 5\n num_ctx 6', 'num_ctx 7 x\n num_ctx 8', 'num_ctx\n\r\t 9\v\f\rjunk',
  'x\rnum_ctx 10', 'num_ctx\rnum_ctx 11', 'num_ctx11', 'num_ctx 12\t',
  'num_ctx ０', 'num_ctx 42\n' + 'x'.repeat(4096), 'x\n'.repeat(4096) + 'num_ctx 42',
]) parameters(s);
for (const s of ['\u00a0num_ctx 10', 'num_ctx\u2003 11', 'num_ctx 12\ufeff', 'x\u2028num_ctx 13', 'num_ctx 14\u2029x']) parameters(s, -1);
const fragments = ['num_ctx', '0', '345', ' ', '\r\n', '\v', '\f', '\t', 'junk', 'x\n', 'num_ctx 512'];
for (let i = 0; i < Number(random); i++) {
  let s = '';
  for (let j = 0; j < 15; j++) s += fragments[(next() >>> 16) % fragments.length];
  parameters(s);
}
for (const k of ['', 'context_length', '.context_length', '🦉.context_length', '.context_lengthx', '.Context_length', 'x.context_length\0']) {
  add(`key ${hex(k)}`, lair.ollamaShowContexts({ model_info: { [k]: 1 } }).max === 1);
}
for (const name of ['', 'delegate', 'work_card', 'ai_targets', 'apply_delegation', 'browser_', 'browser_x',
  'browser', 'Browser_x', 'x_browser_x', '🦉', ...lair.LIGHT_DISALLOWED_CLAUDE_TOOLS, 'agent', 'ToolSearch']) {
  const local = { config: { kind: 'local' }, context: 1 };
  for (const keep of [false, true]) {
    add(`tool ${hex(name)} ${Number(keep)}`, [
      lair.lightAppTools(local, [{ name }], keep).length === 1,
      lair.LIGHT_DISALLOWED_CLAUDE_TOOLS.includes(name),
    ]);
  }
}
for (const value of [-9007199254740992, -1, 0, 1, 9007199254740991, 9007199254740992]) {
  add(`positive ${value}`, lair.positive(value) ?? -1);
}
function running(rows, name = 'm') {
  const list = item => rows.map(item).join(',') || '_';
  const text = key => row => typeof row?.[key] === 'string' ? hex(row[key]) : '~';
  const contexts = list(row => Number.isInteger(row?.context_length) ? row.context_length : '~');
  add(`running ${hex(name)} ${list(text('name'))} ${list(text('model'))} ${contexts}`,
      lair.runningContext({ models: rows }, name) ?? -1);
}
running([]);
running([null, 'm', { name: 'other', context_length: 8 }, { model: 'm', context_length: 12 }]);
for (const context_length of [undefined, '4', 4.5, -5, 0, 1, 9007199254740991, 9007199254740992]) {
  running([{ name: 'm', context_length }, { model: 'm', context_length: 99 }]);
}
running([{ model: '🦉', context_length: 42 }], '🦉');

// Fixed cases (GAPS LMAPWXWY-T1): inputs the random generators rarely make.
fixed = true;
for (let code = 0; code < 32; code++) {
  const ch = String.fromCharCode(code);
  for (const s of [`num_ctx${ch}5`, `${ch}num_ctx 5`, `num_ctx 5${ch}`, `num_ctx 5${ch}x`, `x${ch}num_ctx 5`]) parameters(s);
  running([{ name: `a${ch}`, context_length: 5 }, { model: ch, context_length: 7 }], ch);
  running([{ name: `a${ch}`, context_length: 5 }, { model: ch, context_length: 7 }], `a${ch}`);
  running([{ name: ch, model: ch, context_length: 9 }], 'a');
}
for (const ch of ['\u2028', '\u2029']) {
  running([{ name: `a${ch}`, context_length: 5 }, { model: ch, context_length: 7 }], ch);
  running([{ name: 'a', context_length: 5 }], `a${ch}`);
}
for (const s of ['', 'num_ctx 8', '   num_ctx 8', 'x\rnum_ctx 8', 'num_ctx 9007199254740991', 'num_ctx 9007199254740992',
  '  num_ctx 9007199254740991\r', '\rnum_ctx 9007199254740992']) parameters(s);
for (const c of [0, 1, 4095, 4096, 32767, 32768, limit]) derived(c);
running([{ context_length: 5 }]);
running([{ model: 'm' }]);
running([{ name: 'm' }, { name: 'm', context_length: 3 }]);
running([{ context_length: 5 }, { model: 'm', context_length: 6 }]);
running([{ name: 'x', context_length: 1 }, { name: 'm', context_length: 2 }, { model: 'm', context_length: 3 }]);
running([{ name: 'm', model: 'x', context_length: 4 }], 'x');
running([], 'x');

process.stdout.write(JSON.stringify(cases));
