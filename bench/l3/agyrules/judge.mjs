import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath, posix } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact 417befa1 source lines of src/backend/agy-home.ts (Unicode escapes keep the Korean comments).
const excerpts = [
  ["src/backend/agy-home.ts", 20, [
    "export function agyHomeOf(dataDir: string): string { return join(dataDir, 'engine-homes', 'agy', 'default'); }",
  ]],
  ["src/backend/agy-home.ts", 57, [
    "export function agyCommonEnvironment(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {",
    "  // agy \uac00 \ub5bc\uc5b4 \ub0b8 \uc5c5\ub370\uc774\ud130\uac00 \ub744\uc6b0\ub294 agy --version \uc774 \uc0c8 \ucf58\uc194\uc744 \ubc1b\uc544 Windows Terminal \ucc3d\uc774 \uc7a0\uae50 \ub72c\ub2e4. \ubd80\ubaa8\uc758 \uc228\uae40\uc774 \uc190\uc790\uc5d0\uac8c \uc548 \ub2ff\uc544 \uc790\ub3d9 \uc5c5\ub370\uc774\ud2b8\ub97c \ub048\ub2e4(\uc9d1 PC \uc2e4\uce21 2026-10-21, \uac12\uc740 \ubb38\uc790\uc5f4 'true' \ub9cc \uba39\ub294\ub2e4).",
    "  if (process.platform === 'win32' && !env.AGY_CLI_DISABLE_AUTO_UPDATE) env.AGY_CLI_DISABLE_AUTO_UPDATE = 'true';",
    "  return env;",
    "}",
  ]],
  ["src/backend/agy-home.ts", 66, [
    "  for (const key of Object.keys(env)) {",
    "    if (/^LAIR_(SESSION_ID|PARENT_SESSION_ID|DELEG_.*)$/.test(key) || key === 'CLAUDECODE' || key === 'CLAUDE_CODE_ENTRYPOINT') delete env[key];",
    "  }",
  ]],
  ["src/backend/agy-home.ts", 257, [
    "export async function agyRulePath(path: string): Promise<string> {",
    "  const real = await realpath(path);",
    "  if (/[*\\u0000-\\u001f]/.test(real)) throw new WireError(wire('wireEngine.agy.folder.rulePathChars', { path: real }), `agy \uad8c\ud55c \uaddc\uce59\uc5d0 \uc4f8 \uc218 \uc5c6\ub294 \uae00\uc790\uac00 \uacbd\ub85c\uc5d0 \uc788\uc2b5\ub2c8\ub2e4: ${real}`);",
    "  return real;",
    "}",
  ]],
  ["src/backend/agy-home.ts", 263, [
    "export type AgyRuleKind = 'research' | 'generate' | 'write' | 'check' | 'main-full' | 'main-workspace' | 'main-ask';",
  ]],
  ["src/backend/agy-home.ts", 272, [
    "export function rulesFor(kind: AgyRuleKind, paths: { root?: string; extra?: string[]; web?: boolean; caps?: Pick<WorkerCapabilities, 'shell' | 'web'> } = {}): AgyRules {",
    "  const needRoot = () => { if (!paths.root) throw new Error('agy \uc4f0\uae30 \uaddc\uce59\uc5d0 \ud5c8\uc6a9\ud560 \ud3f4\ub354\uac00 \uc5c6\uc2b5\ub2c8\ub2e4.'); return paths.root; };",
    "  const allowCommand = paths.caps?.shell === 'approval';",
    "  const denyCommand = allowCommand ? [] : ['command(*)'];",
    "  const denyReadUrl = paths.caps?.web === 'policy' && paths.web === true ? [] : ['read_url(*)'];",
    "  switch (kind) {",
    "    case 'research': return { ...(allowCommand ? { allow: ['command(*)'] } : {}), deny: ['write_file(*)', ...denyCommand, ...denyReadUrl, 'execute_url(*)', 'mcp(*)'] };",
    "    case 'generate': return { deny: ['read_file(*)', 'write_file(*)', 'command(*)', 'read_url(*)', 'execute_url(*)', 'mcp(*)'] };",
    "    case 'write': return { allow: [`write_file(${needRoot()})`, ...(allowCommand ? ['command(*)'] : [])], deny: [`write_file(${join(needRoot(), '.git')})`, ...denyCommand, ...denyReadUrl, 'execute_url(*)', 'mcp(*)'] };",
    "    case 'check': return { ...(allowCommand ? { allow: ['command(*)'] } : {}), deny: ['write_file(*)', ...denyCommand, ...denyReadUrl, 'execute_url(*)', 'mcp(*)'] };",
    "    case 'main-workspace': {",
    "      const roots = [needRoot(), ...(paths.extra ?? [])];",
    "      return { allow: roots.map(root => `write_file(${root})`), deny: roots.map(root => `write_file(${join(root, '.git')})`) };",
    "    }",
    "    case 'main-full':",
    "    case 'main-ask': return {};",
    "  }",
    "}",
  ]],
];

const sourceLines = new Map();
const pieces = new Map(excerpts.map(([file, first, lines]) => {
  if (!sourceLines.has(file)) sourceLines.set(file, readFileSync(joinPath(lair, file), 'utf8').split(/\r?\n/));
  lines.forEach((line, i) => assert.equal(sourceLines.get(file)[first + i - 1], line, file + ':' + (first + i)));
  return [first, lines.join('\n')];
}));

// Host facts are fakes: process.platform, realpath (identity), wire/WireError. `join` is POSIX join (real) or the port's
// concat (spec, KD-1): the Windows separator is not ported.
class WireError extends Error { constructor(key) { super(key); this.key = key; } }
const specJoin = (base, ...parts) => (base === '' || base.endsWith('/') ? base : base + '/') + parts.join('/');
const source = [pieces.get(20), pieces.get(57),
  'function filterEnv(env) {\n' + pieces.get(66) + '\n}', pieces.get(257), pieces.get(272)].join('\n').replace(/^export /gm, '');
const load = join => new Function('join', 'process', 'realpath', 'WireError', 'wire',
  stripTypeScriptTypes(source, { mode: 'strip' }) +
  '\nreturn { agyHomeOf, agyCommonEnvironment, filterEnv, agyRulePath, rulesFor };')(join, { platform: 'linux' }, async p => p, WireError, key => key);
const real = load(posix.join);
const spec = load(specJoin);
assert.equal(pieces.get(263), "export type AgyRuleKind = 'research' | 'generate' | 'write' | 'check' | 'main-full' | 'main-workspace' | 'main-ask';");
const kinds = ['research', 'generate', 'write', 'check', 'main-full', 'main-workspace', 'main-ask'];

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const unhex = text => text === '-' ? '' : Buffer.from(text, 'hex').toString();
const row = (...values) => values.map(v => typeof v === 'boolean' ? Number(v) : v).join('\t');
const normal = path => !path.includes('//') && !/(^|\/)\.\.?(\/|$)/.test(path);

// agyHomeOf (KD-1: a non-normal dataDir is concatenated, not normalised).
const dirs = ['/Users/x/.lair', '/Users/x/.lair/', '', '/', 'a', 'a/', '/데이터/폴더', '/a b/c', '/é/😀', '/a//', '/a/./b', '/a/../b',
  '//a', 'a//b', '.', './', '..', '/a/b///', '/x'.repeat(300)];
for (const dir of dirs) {
  const expected = spec.agyHomeOf(dir);
  if (normal(dir)) assert.equal(real.agyHomeOf(dir), expected, 'KD-1 only for non-normal ' + dir);
  add('home/' + JSON.stringify(dir.slice(0, 30)), row('H', hex(dir)), expected, unhex);
}

// agyCommonEnvironment: true when AGY_CLI_DISABLE_AUTO_UPDATE is set to 'true' by the call.
for (const platform of ['win32', 'linux', 'darwin']) {
  for (const current of [undefined, '', 'true', 'false', '0', 'x', ' ']) {
    const env = current === undefined ? {} : { AGY_CLI_DISABLE_AUTO_UPDATE: current };
    const run = new Function('agyCommonEnvironment', 'process', 'env',
      'const original = env.AGY_CLI_DISABLE_AUTO_UPDATE; agyCommonEnvironment(env); return !original && env.AGY_CLI_DISABLE_AUTO_UPDATE === "true";');
    // agyCommonEnvironment reads the factory's process; build a platform-specific one.
    const factory = new Function('process',
      stripTypeScriptTypes(pieces.get(57).replace(/^export /gm, ''), { mode: 'strip' }) + '\nreturn agyCommonEnvironment;')({ platform });
    const set = run(factory, null, env);
    add('auto_update/' + platform + '/' + JSON.stringify(current), row('U', platform === 'win32', current === undefined ? 0 : current.length),
      set, a => a === 'true');
  }
}

// agyEnvironment line 67 (the key filter): true when the key survives.
const keys = ['CLAUDECODE', 'CLAUDE_CODE_ENTRYPOINT', 'LAIR_SESSION_ID', 'LAIR_PARENT_SESSION_ID', 'LAIR_DELEG_', 'LAIR_DELEG_X',
  'LAIR_DELEG_ID_1', 'LAIR_DELEG_a\nb', 'LAIR_DELEG_a\r', 'LAIR_DELEG_ ', 'LAIR_DELEG_x y', 'LAIR_DELEG_‧', 'LAIR_DELEG_‪',
  'LAIR_DELEG_\u0085', 'LAIR_DELEG_é😀', 'LAIR_DELEG_a\n', '\nLAIR_DELEG_a', 'LAIR_DELEG', 'LAIR_DELEG_'.slice(1), 'LAIR_SESSION_IDX',
  'XLAIR_SESSION_ID', 'LAIR_PARENT_SESSION_I', 'LAIR_PARENT_SESSION_ID ', 'claudecode', 'CLAUDECODE ', 'CLAUDE_CODE_ENTRYPOINT2',
  'CLAUDE_CODE', 'PATH', 'HOME', '', 'LAIR_', 'LAIR_SESSION', 'LAIR_PARENT_SESSION_ID\n', 'LAIR_DELEG_' + 'x'.repeat(5000)];
const survives = key => { const env = { [key]: 'v' }; real.filterEnv(env); return key in env; };
for (const key of keys) add('env/' + JSON.stringify(key.slice(0, 30)), row('E', hex(key)), survives(key), a => a === 'true');

// agyRulePath character test: 0 ok, 1 first bad is '*', 2 first bad is a control character.
async function pathCode(path) {
  try { await real.agyRulePath(path); return 0; } catch (error) {
    assert.ok(error instanceof WireError);
    return /[*\u0000-\u001f]/.exec(path)[0] === '*' ? 1 : 2;
  }
}
const paths = ['', '/', '/work/root', '/work/é/😀', '/a*b', '*', '/a/*', '**', '\u0000', '\u001f', ' ', '/a b', '\u007f', '\u0080',
  '/a\nb', '/a\tb', '\r', '/x/\u0001*', '/x/*\u0001', 'a'.repeat(4096), 'a'.repeat(4096) + '*', 'a'.repeat(4096) + '\u0007', ' ', '\u0085'];
for (let c = 0; c < 32; c++) paths.push('/p' + String.fromCharCode(c) + 'q');
for (const path of paths) add('path/' + JSON.stringify(path.slice(0, 20)), row('P', hex(path)), await pathCode(path), Number);

// rulesFor: flattened to `A <rule>` / `D <rule>` lines, allow first (the `allow` key comes first in every result).
function flatten(rules) {
  return [...(rules.allow ?? []).map(r => 'A ' + r + '\n'), ...(rules.deny ?? []).map(r => 'D ' + r + '\n')].join('');
}
function rulesText(lib, kind, root, extra, web, shell, policy) {
  const paths = { ...(root === '' ? {} : { root }), ...(extra.length ? { extra } : {}), web,
    caps: { shell: shell ? 'approval' : 'none', web: policy ? 'policy' : 'none' } };
  return flatten(lib.rulesFor(kinds[kind], paths));
}
function throws(kind, root) {
  try { spec.rulesFor(kinds[kind], root === '' ? {} : { root }); return false; } catch { return true; }
}
const roots = ['/work/root', '/work/root/', '/', '/a b/é/😀', '/a//b', 'rel', '/x'.repeat(100)];
const extras = [[], ['/e1'], ['/e1', '/e2/'], ['/é', '', '/x'], ['', '/x'], ['/x', ''], Array.from({ length: 40 }, (_, i) => '/extra/' + i), ['/a/', '/', '/b b']];
for (let kind = 0; kind < 7; kind++) {
  for (const root of ['', ...roots]) {
    add('needs_root/' + kinds[kind], row('N', kind, hex(root)), throws(kind, root), a => a === 'true');
    if (throws(kind, root)) continue;
    for (const extra of extras) for (const web of [false, true]) for (const shell of [false, true]) for (const policy of [false, true]) {
      const expected = rulesText(spec, kind, root, extra, web, shell, policy);
      if (normal(root) && extra.every(normal)) {
        assert.equal(rulesText(real, kind, root, extra, web, shell, policy), expected, 'KD-1 only for non-normal roots');
      }
      add('rules/' + kinds[kind], row('R', kind, hex(root), hex(extra.join('\n')), web, shell, policy), expected, unhex);
    }
  }
}

let state = Number(seed) >>> 0;
function pick(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[(state >>> 8) % values.length];
}
const bits = ['a', 'é', '😀', '/', '*', ' ', '.', '\u0001', '\n', '\r', ' ', 'LAIR_DELEG_', 'LAIR_SESSION_ID', 'CLAUDECODE', '\u007f'];
for (let i = 0; i < Number(count); i++) {
  let text = '';
  for (let n = 1 + (state % 8); n > 0; n--) text += pick(bits);
  add('path random', row('P', hex(text)), await pathCode(text), Number);
  add('env random', row('E', hex(text)), survives(text), a => a === 'true');
  const kind = pick([0, 1, 2, 3, 4, 5, 6]);
  const root = '/' + text.replace(/\n/g, '_');
  const extra = Array.from({ length: pick([0, 1, 2, 3]) }, () => '/' + pick(bits).replace(/\n/g, '_') + pick(bits).replace(/\n/g, '_'));
  const [web, shell, policy] = [pick([false, true]), pick([false, true]), pick([false, true])];
  if (extra.some(e => e.includes('\n')) || root === '') continue;
  const expected = rulesText(spec, kind, root, extra, web, shell, policy);
  add('rules random', row('R', kind, hex(root), hex(extra.join('\n')), web, shell, policy), expected, unhex);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 256 * 1024 * 1024,
  });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const lines = run.stdout.trimEnd().split('\n');
  assert.equal(lines.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = lines[i].split('|');
    assert.equal(fields.length, 2);
    try {
      assert.deepStrictEqual(fixture.decode(fields[lane === 'hand' ? 0 : 1]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields.map(f => f.slice(0, 80)), e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
