import { readFileSync } from 'node:fs';

const cut = readFileSync(process.argv[2], 'utf8')
  .replace('FAIL_STATES: Record<ProgressFail, readonly StepState[]>', 'FAIL_STATES')
  .replace('statesOf(input: ProgressInput): readonly StepState[] | null', 'statesOf(input)');
const statesOf = new Function(cut + '\nreturn statesOf;')();

const failure = [null, 'invite', 'refused', 'approval', 'local', 'reach'];
const rows = [
  null,
  'fail wait wait wait wait',
  'done fail wait wait wait',
  'done wait blocked wait wait',
  'done wait fail wait wait',
  'done wait fail wait wait',
];
const connectingRow = 'done active wait wait wait';
const connectedRow = 'done done done done done';
const lines = [];

function emit(label, connecting, connected, tag, expected) {
  const result = statesOf({ connecting, connected, fail: failure[tag] });
  const observed = result === null ? 'absent' : 'present ' + result.join(' ');
  if (expected !== undefined && observed !== expected) {
    throw new Error(`${label}: fixed expectation ${expected}, oracle returned ${observed}`);
  }
  lines.push(`${label}\t${+connecting} ${+connected} ${tag}\t${observed}`);
}

for (const connecting of [false, true]) {
  for (const connected of [false, true]) {
    for (let tag = 0; tag < failure.length; tag++) {
      const row = rows[tag] ?? (connecting ? connectingRow : connected ? connectedRow : null);
      const label = `connecting-${+connecting}-connected-${+connected}-${failure[tag] ?? 'none'}`;
      emit(label, connecting, connected, tag, row === null ? 'absent' : 'present ' + row);
    }
  }
}

const seed = 0xafc0a1fc;
let state = seed;

function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

for (let i = 0; i < 20000; i++) {
  const flags = next();
  emit('seeded', Boolean(flags & 1), Boolean(flags & 2), next() % failure.length);
}

process.stderr.write(`seed=0x${seed.toString(16)}\n`);
process.stdout.write(lines.join('\n') + '\n');
