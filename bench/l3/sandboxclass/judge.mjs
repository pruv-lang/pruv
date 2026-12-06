import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact 417befa1 source lines of src/backend/codex-sandbox-probe.ts (Unicode escapes keep the Korean comments).
const excerpts = [
  ["src/backend/codex-sandbox-probe.ts", 14, [
    "const TIMEOUT_MS = 10_000;",
    "const MAX_OUTPUT = 4 * 1024;",
    "const CACHE_MS = 10 * 60 * 1000;",
    "/** \ub9c9\ud798\u00b7\ubbf8\ud655\uc778 \uacb0\uacfc\ub294 \uc9e7\uac8c\ub9cc \uc4f4\ub2e4: \uc0ac\uc6a9\uc790\uac00 \uc815\ucc45\uc744 \uc801\uc7ac\ud55c \uc9c1\ud6c4 \ub2e4\uc2dc \ud655\uc778\ud558\uba74 \uc0c8 \uc2dc\ud5d8\uc744 \ud558\uac8c \ud55c\ub2e4. */",
    "const CACHE_FAILED_MS = 60 * 1000;",
    "const REVISION_FILE = '/sys/kernel/security/apparmor/revision';",
    "const CACHE_LIMIT = 8;",
    "const POLICY_DIR = '/etc/apparmor.d';",
    "const BWRAP_PROFILE = `${POLICY_DIR}/bwrap-userns-restrict`;",
    "const EXTRA_PROFILE = '/usr/share/apparmor/extra-profiles/bwrap-userns-restrict';",
    "const RESTRICT_FILE = '/proc/sys/kernel/apparmor_restrict_unprivileged_userns';",
    "const MAX_POLICY_FILES = 500;",
    "const MAX_POLICY_BYTES = 1024 * 1024;",
  ]],
  ["src/backend/codex-sandbox-probe.ts", 128, [
    "const ARGUMENT_REJECTED = /error: (unexpected argument '(-P|--permission-profile|-C|--cd)'|unrecognized subcommand|the following required arguments were not provided)/;",
  ]],
  ["src/backend/codex-sandbox-probe.ts", 204, [
    "function firstLine(text: string): string {",
    "  const lines = text.split(/\\r?\\n/).map(line => line.trim()).filter(Boolean);",
    "  // 'error: ... not provided:' \ucc98\ub7fc \ub4a4\uac00 \ub2e4\uc74c \uc904\uc5d0 \uc788\ub294 \uae00\uc740 \ub450 \uc904\uc744 \uc787\ub294\ub2e4.",
    "  const joined = lines[0]?.endsWith(':') && lines[1] ? `${lines[0]} ${lines[1]}` : lines[0];",
    "  return joined?.slice(0, 200) ?? '';",
    "}",
    "",
  ]],
  ["src/backend/codex-sandbox-probe.ts", 247, [
    "async function classify(result: RunResult, environment: Environment): Promise<EngineSandboxNote | undefined> {",
    "  if (!result.problem && result.code === 0) return undefined;",
    "  const output = result.output;",
    "  const line = firstLine(output) || result.problem || '';",
    "  if (result.problem) return unchecked(line);",
    "  if (!output.includes('bwrap')) return unchecked(line);",
    "  const apt = existsSync('/usr/bin/apt');",
    "  const bwrap = environment.bwrap?.real;",
    "  if (!bwrap) return blocked('bwrap-missing', wire('wireEngine.sandbox.bwrap-missing'), apt ? ['sudo apt install bubblewrap'] : undefined);",
    "  if (!environment.restricted) return blocked('other', wire('wireEngine.sandbox.other', { line }));",
    "  if (!output.includes('setting up uid map: Permission denied') && !output.includes('loopback: Failed RTM_NEWADDR')) {",
    "    return blocked('apparmor-userns-maybe', wire('wireEngine.sandbox.apparmor-userns-maybe', { line }));",
    "  }",
    "  if (bwrap !== '/usr/bin/bwrap') return blocked('bwrap-path', wire('wireEngine.sandbox.bwrap-path', { path: bwrap }));",
    "  const policy = await bwrapPolicyExists(bwrap);",
    "  if (policy === 'exists') return blocked('existing-policy', wire('wireEngine.sandbox.existing-policy'));",
    "  if (policy === 'unknown') return blocked('apparmor-userns', wire('wireEngine.sandbox.apparmor-userns-unverified'));",
    "  const commands = [",
    "    ...(!existsSync(EXTRA_PROFILE) && apt ? ['sudo apt install apparmor-profiles'] : []),",
    "    `sudo install -m 0644 ${EXTRA_PROFILE} ${BWRAP_PROFILE}`,",
    "    `sudo apparmor_parser -r ${BWRAP_PROFILE}`,",
    "  ];",
    "  return blocked('apparmor-userns', wire('wireEngine.sandbox.apparmor-userns'), commands);",
    "}",
    "",
    "function remember(key: string, note: EngineSandboxNote | undefined): void {",
    "  cache.delete(key);",
    "  cache.set(key, { at: Date.now(), note });",
    "  while (cache.size > CACHE_LIMIT) cache.delete(cache.keys().next().value as string);",
    "}",
    "",
  ]],
  ["src/backend/codex-sandbox-probe.ts", 315, [
    "  const cached = cache.get(key);",
    "  if (cached && Date.now() - cached.at < (cached.note ? CACHE_FAILED_MS : CACHE_MS)) { last = cached.note; return cached.note; }",
  ]],
];

const sourceLines = new Map();
const lairCopy = excerpts.map(([file, first, lines]) => {
  if (!sourceLines.has(file)) sourceLines.set(file, readFileSync(join(lair, file), 'utf8').split(/\r?\n/));
  lines.forEach((line, i) => assert.equal(sourceLines.get(file)[first + i - 1], line, file + ':' + (first + i)));
  return lines.join('\n');
}).join('\n');
const pieces = new Map(excerpts.map(([, first, lines]) => [first, lines.join('\n')]));

// Host facts (existsSync, bwrapPolicyExists, wire, unchecked, blocked, cache) are fakes; the pinned code runs as written.
const host = { apt: false, extra: false, policy: 'none' };
const cache = new Map();
const factory = new Function('host', 'cache', 'existsSync', 'bwrapPolicyExists', 'wire', 'wireKo', 'unchecked', 'blocked',
  'abortError', 'message', 'mkdtemp',
  stripTypeScriptTypes([pieces.get(14), pieces.get(128), pieces.get(204), pieces.get(247)].join('\n')
    .replace(/^export /gm, ''), { mode: 'strip' }) +
  '\nreturn { firstLine, classify, remember, ARGUMENT_REJECTED, constants: [TIMEOUT_MS, MAX_OUTPUT, CACHE_MS,' +
  ' CACHE_FAILED_MS, CACHE_LIMIT, MAX_POLICY_FILES, MAX_POLICY_BYTES] };');
const unchecked = line => ({ state: 'unchecked', line });
const blocked = (cause, textI18n, commands) => ({ state: 'blocked', cause, textI18n, commands });
const { firstLine, classify, remember, ARGUMENT_REJECTED, constants } = factory(host, cache,
  path => path === '/usr/bin/apt' ? host.apt : path === '/usr/share/apparmor/extra-profiles/bwrap-userns-restrict' ? host.extra : false,
  async () => host.policy, (key, args) => ({ key, args }), () => '', unchecked, blocked);

// The pinned cache-age test of probeCodexSandbox, evaluated with a fake clock.
const ageLine = pieces.get(315).split('\n')[1];
const ageMatch = /if \((cached && Date\.now\(\) - cached\.at < \(cached\.note \? CACHE_FAILED_MS : CACHE_MS\))\)/.exec(ageLine);
assert.ok(ageMatch);
const fresh = new Function('age', 'failed', 'CACHE_FAILED_MS', 'CACHE_MS',
  'const cached = { at: 0, note: failed ? {} : undefined }; const Date = { now: () => age }; return ' + ageMatch[1] + ';');

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const row = (...values) => values.map(v => typeof v === 'boolean' ? Number(v) : v).join('\t');

add('constants', 'K', constants.join(','));

const alternatives = ["error: unexpected argument '-P'", "error: unexpected argument '--permission-profile'",
  "error: unexpected argument '-C'", "error: unexpected argument '--cd'", 'error: unrecognized subcommand',
  'error: the following required arguments were not provided'];
const rejectTexts = ['', 'error:', ...alternatives, ...alternatives.map(t => 'pre\n' + t + ' post'),
  ...alternatives.map(t => t.slice(0, -1)), ...alternatives.map(t => t.slice(1)),
  "error: unexpected argument '-X'", "error: unexpected argument '-p'", "error: unexpected argument '--cd", "error: unexpected argument '--cdx'",
  'Error: unrecognized subcommand', 'error:  unrecognized subcommand', 'é error: unrecognized subcommand é',
  'x'.repeat(29), 'x'.repeat(4096) + alternatives[5], alternatives[5] + 'x'.repeat(4096)];
for (const text of rejectTexts) add('argument/' + JSON.stringify(text.slice(0, 40)), row('G', hex(text)), ARGUMENT_REJECTED.test(text), a => a === 'true');

const classifyCode = async (code, problemLen, output, state, restricted, apt, extra, policy) => {
  host.apt = apt; host.extra = extra; host.policy = ['exists', 'none', 'unknown'][policy];
  const environment = { restricted, ...(state ? { bwrap: { real: state === 1 ? '/usr/bin/bwrap' : '/opt/bwrap' } } : {}) };
  const note = await classify({ code, output, ...(problemLen ? { problem: 'p'.repeat(problemLen) } : {}) }, environment);
  if (!note) return 0;
  if (note.state === 'unchecked') return 1;
  switch (note.cause) {
    case 'bwrap-missing': return note.commands ? 3 : 2;
    case 'other': return 4;
    case 'apparmor-userns-maybe': return 5;
    case 'bwrap-path': return 6;
    case 'existing-policy': return 7;
    case 'apparmor-userns':
      if (!note.commands) return 8;
      return note.commands.length === 3 ? 10 : 9;
  }
  throw Error('unmapped ' + JSON.stringify(note));
};
const outputs = ['', 'bwrap', 'noise', 'bwra', 'Bwrap', 'x bwrap y', 'bwrap: setting up uid map: Permission denied',
  'bwrap loopback: Failed RTM_NEWADDR', 'bwrap setting up uid map: permission denied', 'uid map: Permission denied bwrap',
  'bwrap: loopback: Failed RTM_NEWADDR: x', 'é bwrap: setting up uid map: Permission denied'];
for (const code of [0, 1, -1]) for (const problemLen of [0, 3]) for (const output of outputs) {
  for (const state of [0, 1, 2]) for (const restricted of [false, true]) for (const apt of [false, true]) {
    for (const extra of [false, true]) for (const policy of [0, 1, 2]) {
      add('classify', row('C', code, problemLen, hex(output), state, restricted, apt, extra, policy),
        await classifyCode(code, problemLen, output, state, restricted, apt, extra, policy), Number);
    }
  }
}

const budget = 200;
const lineTexts = ['', '\n\n', ' \r\n\t\n', 'abc', '  abc  \n', '\r\nabc\r\n', 'abc\r\ndef', 'abc:\ndef', 'abc:\n\n  \n def \n ghi',
  'abc:\n', 'abc:\n \n', 'abc: \n def', 'a\rb\nc', 'a\u000bb', '\u000b\u000c a \u000c', ':\n:', ':\nx', 'x:\ny:\nz',
  'é:\nü', '😀:\n😀', 'a'.repeat(199) + ':\nb', 'a'.repeat(198) + ':\nb', 'a'.repeat(200) + ':\nb', 'a'.repeat(201) + ':\nb',
  'a'.repeat(197) + ':\nbcdef', 'a'.repeat(199) + '\nb', 'a'.repeat(200), 'a'.repeat(201), 'a'.repeat(400),
  'é'.repeat(100), 'é'.repeat(101), 'é'.repeat(199) + ':\nx', '€'.repeat(150), '😀'.repeat(100), '😀'.repeat(101),
  'a' + '😀'.repeat(100), 'a'.repeat(198) + '😀', 'a'.repeat(199) + '😀', 'a'.repeat(197) + '😀' + 'b', 'a'.repeat(196) + ':\n' + '😀😀',
  'a'.repeat(197) + ':\n' + '😀', 'a'.repeat(196) + ':\n😀', 'a'.repeat(195) + ':\n😀b', ' \r\n'.repeat(500) + 'x:\n' + '\n'.repeat(50) + 'y',
  'x'.repeat(5000), 'é\u0085x', '\u0085x:\n\u180ey', 'x\u200b', '\u200bx'];
// KD-1: JS trim() also drops non-ASCII space; the Pruv entry trims ASCII whitespace only, so these are judged against the Pruv rule.
const kdTexts = ['\u00a0abc', 'abc\u3000', '\u2028abc\u2029', '\ufeffabc', 'abc:\n\u00a0def'];
function expectedLine(text) {
  let result = firstLine(text);
  // KD-2: JS slice can leave half of a surrogate pair; the Pruv entry keeps whole code points.
  if (/[\ud800-\udbff]$/.test(result)) result = result.slice(0, -1);
  return result;
}
function decodeLine(text) {
  const bytes = Buffer.from(text);
  return answer => {
    const [start, len, second, secondLen, join] = answer.split(',').map(Number);
    let out = bytes.subarray(start, start + len).toString();
    if (join) out += ' ' + bytes.subarray(second, second + secondLen).toString();
    return out;
  };
}
const asciiTrim = value => value.replace(/^[\t-\r ]+|[\t-\r ]+$/g, '');
for (const text of lineTexts) add('first_line/' + JSON.stringify(text.slice(0, 30)), row('L', hex(text)), expectedLine(text), decodeLine(text));
for (const text of kdTexts) {
  // Judged against the TS rule with an ASCII-only trim; the Node run asserts the real trim differs.
  const lines = text.split(/\r?\n/).map(asciiTrim).filter(Boolean);
  const joined = lines[0]?.endsWith(':') && lines[1] ? lines[0] + ' ' + lines[1] : lines[0];
  assert.notEqual(firstLine(text), joined ?? '', 'KD-1 must differ from the TS trim: ' + JSON.stringify(text));
  add('first_line KD-1/' + JSON.stringify(text), row('L', hex(text)), (joined ?? '').slice(0, 200), decodeLine(text));
}

for (const age of [-1, 0, 1, 59999, 60000, 60001, 599999, 600000, 600001, 2 ** 40]) for (const failed of [false, true]) {
  add('cache_fresh', row('F', age, failed), fresh(age, failed, constants[3], constants[2]), a => a === 'true');
}

function rememberOrder(order, key) {
  cache.clear();
  for (const k of order) cache.set(String(k), { at: 0 });
  remember(String(key), undefined);
  return [...cache.keys()].map(Number);
}
for (let size = 0; size <= 8; size++) {
  const order = Array.from({ length: size }, (_, i) => 10 + i);
  for (const key of [1, ...order, 99]) {
    add('remember/' + size, row('O', order.join(','), key), rememberOrder(order, key), a => a.split(',').map(Number));
  }
}

let state = Number(seed) >>> 0;
function pick(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[(state >>> 8) % values.length];
}
const pieceList = ['a', 'bc', ' ', '\n', '\r\n', '\t', ':', ': ', 'é', '€', '😀', 'x'.repeat(60), 'bwrap', 'error: unrecognized subcommand'];
for (let i = 0; i < Number(count); i++) {
  let text = '';
  for (let n = 1 + (state % 12); n > 0; n--) text += pick(pieceList);
  add('first_line random', row('L', hex(text)), expectedLine(text), decodeLine(text));
  add('argument random', row('G', hex(text)), ARGUMENT_REJECTED.test(text), a => a === 'true');
  const code = pick([0, 1]); const problemLen = pick([0, 0, 2]); const stateB = pick([0, 1, 2]);
  const restricted = pick([false, true]); const apt = pick([false, true]); const extra = pick([false, true]); const policy = pick([0, 1, 2]);
  add('classify random', row('C', code, problemLen, hex(text), stateB, restricted, apt, extra, policy),
    await classifyCode(code, problemLen, text, stateB, restricted, apt, extra, policy), Number);
  const order = Array.from({ length: pick([0, 3, 7, 8]) }, (_, j) => 10 + j).sort(() => pick([-1, 1]));
  const key = pick([1, 99, ...order]);
  add('remember random', row('O', order.join(','), key), rememberOrder(order, key), a => a.split(',').map(Number));
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 64 * 1024 * 1024,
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
      if (differences++ < 12) console.error(i, fixture.label, fields, e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
