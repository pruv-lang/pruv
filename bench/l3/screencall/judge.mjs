import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { inspect, isDeepStrictEqual } from 'node:util';

const [tree, seed, trials, ...outputs] = process.argv.slice(2);

// SHA-256 prefixes for each source line at 6e7cbdaa, including blank lines.
const screenPins = `
4848cd62314da79a
8cdeb73178dd2d22
e3b0c44298fc1c14
c746a74915c3a374
c0e77e8fd1360a0f
81125e0fcac7b15e
7a5fd7e07cd1420a
4bc2ffe3a8b21a54
a882c4c19301bae9
6fb834185db583d5
737db166c79ae98e
782036f0a04c8a87
d10b36aa74a59bcf
e3b0c44298fc1c14
d86d44212a761a07
64cdd66684ed64f4
e3b0c44298fc1c14
8d64a30d9de151b6
428ac401a3bbf33c
7c0b60be88b6508b
533a9f1155720e5e
3acd5d2e1b496baa
4302e1a8a1db86bc
17ec4fd0212a7f97
470d97de1f675ce9
ad0c756e19429a82
0b646abeedbe5c49
26e8afe5c3195826
16766aa3913c819c
0534c34ab2a75c82
b1624e1688fe583f
ee4adb7786e1342d
5c0254acd0251619
d10b36aa74a59bcf
`;
const instructionPins = `
0676c395c0204aca
c973aada79f4132f
1896b021349be59e
b0e83c748d8e5549
650db36d27fbcf0e
6e4cbbbd1bee95b9
e3b0c44298fc1c14
749ad8600df0eea7
5f9b80e84c1283ad
2bc71648092e9f50
5364e259919721da
ce6c75d1f0b7d2fc
40434698bde8efe2
3077b849b2b4d70e
ca77386df07c7c65
98e26e888e554854
dac71f61b038bec2
c11dab0dfb37d61e
e3b0c44298fc1c14
8d64a30d9de151b6
562950fd1b51b3d2
7d7ecd245f4d0b8b
7deee8b346556c18
fe190ddd459107de
5c9dc3988a6ef2b6
3fa1d1d86207d607
533a9f1155720e5e
179e5570c4a6b162
0d76ce028cb5a8f0
9b66bf6a9dc0769f
61fc61ef256b3070
10f1d19c24cc189b
2d8c0a34d9a0cdbf
3adbf7a3f28e93a7
d10b36aa74a59bcf
e3b0c44298fc1c14
5f5cbf669a334dc9
90297a58b51ff1b7
11b2f59fd6b08cef
d10b36aa74a59bcf
e3b0c44298fc1c14
15db6ce35908ed9d
`;

function pinned(file, first, pins) {
  const lines = fs.readFileSync(path.join(tree, file), 'utf8').split(/\r?\n/);
  const hashes = pins.trim().split(/\s+/);
  const fragment = lines.slice(first - 1, first - 1 + hashes.length);
  assert.equal(fragment.length, hashes.length, file);
  if (first === 1) assert.deepEqual(lines.slice(hashes.length), [''], file);
  fragment.forEach((line, index) => {
    assert.equal(createHash('sha256').update(line).digest('hex').slice(0, 16),
      hashes[index], file + ':' + (first + index));
  });
  return fragment.join('\n') + '\n';
}

const names = [
  'report', 'memoryCore', 'memory', 'nextCodex', 'next', 'questionCore', 'question',
  'web', 'mention', 'feedback', 'appData', 'newWorkCore', 'newWork', 'appActionsCore',
  'subSessionsCore', 'appActions', 'subSessions', 'processLifetimeCore', 'processLifetime',
  'narration', 'answerLanguage',
];

const stage = path.join(tree, 'oracle');
fs.mkdirSync(stage, { recursive: true });
const write = (file, source) => fs.writeFileSync(path.join(stage, file), source);
const load = file => import(pathToFileURL(path.join(stage, file)));

write('wire.mjs', pinned('src/shared/app-action-wire.ts', 90, 'fe6a56b614d0d0fc'));
write('screen-command-call.ts', pinned('src/logic/screen-command-call.ts', 1, screenPins)
  .replace("'../shared/app-action-wire'", "'./wire.mjs'"));
write('app-instructions.ts', pinned('src/logic/app-instructions.ts', 1, instructionPins)
  .replace("'../shared/reply-blocks.js'", "'./reply-blocks.mjs'")
  .replace("'../shared/engine-text.js'", "'./engine-text.mjs'")
  .replace("'../shared/core-types.js'", "'./core-types.mjs'"));
write('reply-blocks.mjs', 'export const MEMORY_DELIM = "memory", NEXT_DELIM = "next", REPORT_DELIM = "report";\n');
write('core-types.mjs', 'export {};\n');

const delimiterArgs = { report: 'report', memory: 'memory', nextCodex: 'next', next: 'next' };
const entries = names.map((name, code) => {
  const value = JSON.stringify(String(code));
  if (name.endsWith('Core')) return name + ': ' + value;
  const args = Object.hasOwn(delimiterArgs, name) ? [delimiterArgs[name]] : [];
  return name + ': (...args) => { assert.deepEqual(args, ' + JSON.stringify(args) + '); return ' + value + '; }';
});
write('engine-text.mjs', "import assert from 'node:assert/strict';\n" +
  'export const ENGINE_TEXT = { appRules: {' + entries.join(',') + ',viewNote: () => ""} };\n' +
  'export const engineText = rules => rules;\n');

const { parseScreenCommandCall } = await load('screen-command-call.ts');
const { appInstructions } = await load('app-instructions.ts');
const encoder = new TextEncoder();
const finite = value => typeof value === 'number' && Number.isFinite(value);
const nonnegative = value => typeof value === 'number' && value >= 0;
const kind = value => typeof value === 'string' ? 0 : typeof value === 'boolean' ? 1 : finite(value) ? 2 : 3;
const plain = value => value !== null && typeof value === 'object' && !Array.isArray(value)
  && [Object.prototype, null].includes(Object.getPrototypeOf(value));
const jsonBytes = value => encoder.encode(JSON.stringify(value)).length;

function callCase(call) {
  const { callId, command, sessionId, args, remainingMs, deadlineAt, windowHidden } = call ?? {};
  const plainArgs = plain(args);
  const kinds = plainArgs ? Object.values(args).map(kind) : [];
  const bytes = plainArgs && kinds.every(code => code <= 2) ? jsonBytes(args) : 0;
  const session = sessionId === undefined ? 0 : typeof sessionId === 'string' ? 1 : 2;
  const fields = [[1, 'sessionId', sessionId], [2, 'args', args], [4, 'remainingMs', remainingMs],
    [8, 'deadlineAt', deadlineAt], [16, 'windowHidden', true]];
  return {
    label: call,
    wire: ['call', ...[Boolean(call), typeof callId === 'string', callId === '', typeof command === 'string',
      session, args !== undefined, plainArgs, bytes, finite(remainingMs), nonnegative(remainingMs),
      finite(deadlineAt), nonnegative(deadlineAt), windowHidden === true, kinds.length, ...kinds].map(Number)],
    expected: parseScreenCommandCall(call),
    rebuild(mask) {
      if (mask === -1) return null;
      if (!Number.isInteger(mask) || mask < 0 || mask > 31) return { invalidMask: mask };
      return { callId, command, ...Object.fromEntries(fields.filter(([bit]) => (mask & bit) !== 0)
        .map(([, key, value]) => [key, value])) };
    },
  };
}

function sectionCase(options) {
  return {
    label: options,
    wire: ['sections', ...[options?.appActions !== false, options?.guides !== false,
      options?.memory !== false, options?.web !== false, options?.engine === 'codex'].map(Number)],
    expected: appInstructions('en', options).split('\n\n'),
    rebuild: codes => Array.isArray(codes) && codes.every(code =>
      Number.isInteger(code) && code >= 0 && code < names.length) ? codes.map(String) : codes,
  };
}

function* fixtures() {
  const basic = { callId: '호출', command: '실행' };
  const times = [undefined, null, -1, -0, 0, 0.25, 5, NaN, Infinity, -Infinity, '0', true, {}];
  const validArgs = Object.assign(Object.create(null), { text: '한😀', flag: false, n: -0 });
  class Args { text = 'plain-looking'; }
  const values = ['', '한\n😀', true, false, 0, -0, 5, -1.25, null, undefined, {}, [],
    () => 0, NaN, Infinity, -Infinity];
  const argsCases = [undefined, null, 0, 5, 'x', [], new Args(), {}, validArgs,
    ...values.map(value => ({ first: 'ok', value, last: false }))];
  for (const target of [4095, 4096, 4097]) {
    for (const prefix of ['', '한😀é']) {
      const args = { x: prefix };
      args.x += 'a'.repeat(target - jsonBytes(args));
      assert.equal(jsonBytes(args), target);
      argsCases.push(args);
    }
  }
  for (const args of argsCases) yield callCase({ ...basic, args });
  for (const value of [undefined, null, 0, 5, 'x', [], new Args(), Object.create(null), false, {}]) {
    yield callCase(value);
  }
  for (const key of ['callId', 'command', 'sessionId', 'windowHidden']) {
    for (const value of [...values, 'x', 'true', 1]) yield callCase({ ...basic, [key]: value });
  }
  for (const remainingMs of times) {
    for (const deadlineAt of times) yield callCase({ ...basic, remainingMs, deadlineAt });
  }
  for (let mask = 0; mask < 32; mask++) {
    yield callCase({ ...basic, sessionId: mask & 1 ? '' : undefined, args: mask & 2 ? validArgs : undefined,
      remainingMs: mask & 4 ? -0 : NaN, deadlineAt: mask & 8 ? 42 : Infinity,
      windowHidden: mask & 16 ? true : 'true' });
  }

  const settings = [undefined, true, false];
  yield sectionCase(undefined);
  for (const appActions of settings)
    for (const guides of settings)
      for (const memory of settings)
        for (const web of settings)
          for (const engine of [undefined, 'codex', 'claude'])
            yield sectionCase({ appActions, guides, memory, web, engine });

  let state = Number(BigInt(seed) & 0xffffffffn);
  const next = () => (state = (Math.imul(1664525, state) + 1013904223) >>> 0);
  const pick = list => list[(next() >>> 8) % list.length];
  for (let i = 0; i < Number(trials); i++) {
    const args = pick([pick(argsCases), Object.fromEntries(Array.from({ length: pick([1, 4, 16, 64]) },
      (_, j) => ['k' + j, pick(i % 2 ? values : values.slice(0, 8))]))]);
    yield callCase({ callId: pick([basic.callId, 'x', 'id-' + next(), '', 5]),
      command: pick([basic.command, '', 0]), sessionId: pick([undefined, '', 's', null]),
      args, remainingMs: pick(times), deadlineAt: pick(times), windowHidden: pick([1, true, 'true', undefined]) });
  }
}

const cases = [...fixtures()];
if (outputs[0] === '--wire') {
  fs.writeFileSync(outputs[1], cases.map(({ wire }) => wire.join(' ')).join('\n') + '\n');
  console.log(cases.length);
} else {
  console.log(JSON.stringify(outputs.map(file => {
    const got = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(JSON.parse);
    assert.equal(got.length, cases.length);
    let differences = 0;
    const examples = [];
    cases.forEach(({ label, expected, rebuild }, i) => {
      const actual = rebuild(got[i]);
      if (!isDeepStrictEqual(expected, actual)) {
        differences++;
        if (examples.length < 5) examples.push({
          index: i, input: inspect(label), expected: inspect(expected), actual: inspect(actual),
        });
      }
    });
    return { differences, examples };
  })));
}
