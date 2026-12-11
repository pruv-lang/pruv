import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';

const SEED = 0x6713a9fb;
const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const constants = [lines[7], lines[9]].join('\n').replaceAll('export ', '');
const declaration = lines.slice(22, 27).join('\n')
  .replace('export ', '').replaceAll(': string', '').replace(': boolean', '');
assert.match(declaration, /function macArgsRunBridgeHost\(/);
const oracle = source => new Function(`${constants}\n${source}\nreturn macArgsRunBridgeHost;`)();
const reference = oracle(declaration);
const suffix = '/Contents/Resources/app/dist/desktop/browser-bridge-host.cjs';
const executable = install => `${install}/Contents/MacOS/Lair`;
const head = (install, exe = executable(install)) => `${exe} ${install}${suffix}`;
const root = '/Applications/Lair Beta.app';
const fixture = (name, args, expected, install = root, exe = executable(install)) =>
  ({ name, args, expected, install, exe });
const fixed = [
  fixture('exact', head(root), true),
  fixture('trailing arguments', `${head(root)} --debug 12`, true),
  fixture('trailing ASCII space', `${head(root)} `, true),
  fixture('tab after script', `${head(root)}\t--debug`, false),
  fixture('nonbreaking space after script', `${head(root)}\u00a0--debug`, false),
  fixture('tab before install', `${executable(root)}\t${root}${suffix}`, false),
  fixture('script-name suffix', `${head(root)}.bak`, false),
  fixture('wrong script root', `${executable(root)} /Other/Lair.app${suffix}`, false),
  fixture('intervening flag', `${executable(root)} --inspect ${root}${suffix}`, false),
  fixture('wrong executable root', head(root, '/Other/Lair'), false, root, '/Other/Lair'),
  fixture('args executable differs from comm', `${head(root)}`, false, root, `${executable(root)}Dev`),
  fixture('basename only', `${executable(root)} browser-bridge-host.cjs`, false),
  fixture('empty install', head(''), true, ''),
  fixture('all empty', '', false, '', ''),
  fixture('unicode and repeated slashes', head('/한😀// Lair.app'), true, '/한😀// Lair.app'),
  fixture('quoted executable', `"${executable(root)}" ${root}${suffix}`, false),
  fixture('nested executable', head(root, `${executable(root)}/nested`), true, root, `${executable(root)}/nested`),
  fixture('executable prefix only', head(root, `${root}/Contents/MacOS/`), true, root, `${root}/Contents/MacOS/`),
];
const run = (fn, { args, install, exe }) => fn(args, install, exe);
for (const test of fixed) assert.equal(run(reference, test), test.expected, test.name);

function mutate(from, to) {
  assert.ok(declaration.includes(from), `missing mutation anchor ${from}`);
  return oracle(declaration.replace(from, to));
}
const mutants = {
  'basename-only': mutate('return args === head || args.startsWith(`${head} `);',
    'return args.startsWith(`${exePath} `) && /(?: |\\/)browser-bridge-host\\.cjs(?: |$)/u.test(args);'),
  'unrestricted-prefix': mutate('args.startsWith(`${head} `)', 'args.startsWith(head)'),
  'missing-executable-check': mutate('if (!exePath.startsWith(`${installPath}/Contents/MacOS/`)) return false;', ''),
  'any-whitespace': mutate('args.startsWith(`${head} `)', 'args.startsWith(head) && /\\s/u.test(args[head.length] ?? "")'),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.find(test => run(mutant, test) !== test.expected);
  assert.ok(witness, `mutant survives: ${name}`);
  console.log(`MUTANT ${name} killed by ${witness.name}`);
}

let state = SEED;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}

const alphabet = ['a', 'b', '/', ' ', '한', 'é', '😀', '\t', '\u0000'];
const pathPart = max => Array.from({ length: random(max + 1) }, () => alphabet[random(alphabet.length)]).join('');
const seeded = Array.from({ length: 20_000 }, (_, i) => {
  const install = pathPart(128);
  const nested = `${executable(install)}${pathPart(64)}`;
  const good = head(install, nested);
  switch (i % 10) {
    case 0: return fixture(i, good, undefined, install, nested);
    case 1: return fixture(i, good + ' ' + pathPart(100), undefined, install, nested);
    case 2: return fixture(i, '!' + good, undefined, install, nested);
    case 3: return fixture(i, good.slice(0, -1) + '!', undefined, install, nested);
    case 4: return fixture(i, good + '\t', undefined, install, nested);
    case 5: return fixture(i, head(install, '!' + nested), undefined, install, '!' + nested);
    case 6: return fixture(i, good, undefined, install + '!', nested);
    case 7: return fixture(i, good.slice(0, nested.length + 1), undefined, install, nested);
    case 8: return fixture(i, pathPart(200), undefined, install, pathPart(150));
    default: return fixture(i, good, undefined, install, nested + pathPart(20));
  }
});
const tests = [...fixed, ...seeded];
const expected = tests.map(test => String(run(reference, test)));
const packets = tests.map(({ args, install, exe }) =>
  [args, install, exe].map(value => Buffer.from(value).toString('hex')).join(',')).join('\n') + '\n';

for (const runner of process.argv.slice(3)) {
  const result = spawnSync(runner, { input: packets, encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  const actual = result.stdout.trimEnd().split('\n');
  assert.equal(actual.length, expected.length, runner);
  for (let i = 0; i < expected.length; i++) assert.equal(actual[i], expected[i], `${runner}: ${tests[i].name}`);
  console.log(`PASS ${runner}: ${fixed.length} fixed + ${seeded.length} seeded, seed 0x${SEED.toString(16)}`);
}
