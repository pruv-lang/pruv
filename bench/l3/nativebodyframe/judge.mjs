import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const commit = '9a79dbfbcfb9570de932c12e48ba00f3c54ee009';
const source = 'src/desktop/browser/chrome/wire.ts';
const pin = '04354b1b7c1242dc2df1552f037bbed7325717987e59040f617cacf419cea019';
const args = process.argv.slice(2);
const copyAt = args.indexOf('--lair-copy');
const blob = copyAt === -1
  ? execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'),
    'show', `${commit}:${source}`])
  : readFileSync(join(args[copyAt + 1], source));
assert.equal(createHash('sha256').update(blob).digest('hex'), pin);
console.log(`source ${commit} ${pin} (${copyAt < 0 ? 'Git' : 'copy'})`);
if (args.includes('--pin-only')) process.exit(0);

const declarations = blob.toString('utf8').split('\n').slice(65, 70).join('\n')
  .replace('export function frameOf(body: Buffer): Buffer', 'function frameOf(body)');
const frameOf = new Function('Buffer', `${declarations}\nreturn frameOf;`)(Buffer);
const seed = 0x41a6c728;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const cases = [Buffer.alloc(0), Buffer.from([0, 255, 0, 128, 255])];
for (const n of [255, 256, 65535, 65536, 16 * 1024 * 1024]) {
  const body = Buffer.alloc(n);
  body[0] = 255;
  body[n >>> 1] = 128;
  body[n - 1] = 254;
  cases.push(body);
}
for (let i = 0; i < 20000; i++) {
  const body = Buffer.alloc(random() % 129);
  for (let j = 0; j < body.length; j++) body[j] = random() & 255;
  cases.push(body);
}

function word(value) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
}
const input = Buffer.concat([word(cases.length), ...cases.flatMap(body => [word(body.length), body])]);
const expected = Buffer.concat(cases.map(body => {
  const frame = frameOf(body);
  assert.equal(frame.readUInt32LE(0), body.length);
  assert.equal(frame.length, body.length + 4);
  assert(frame.subarray(4).equals(body));
  return frame;
}));
const runnerAt = args.indexOf('--runners');
assert(runnerAt !== -1, 'pass --runners followed by label=runner arguments');
for (const spec of args.slice(runnerAt + 1)) {
  const divider = spec.indexOf('=');
  const label = spec.slice(0, divider);
  const actual = execFileSync(spec.slice(divider + 1), { input, maxBuffer: 32 * 1024 * 1024 });
  if (label.startsWith('mutant:')) {
    assert(!actual.equals(expected), `surviving mutant: ${label}`);
    console.log(`killed ${label}`);
  } else {
    assert(actual.equals(expected), `${label} and JS frames differ`);
    console.log(`JS/${label}: ${cases.length} complete frames (${expected.length} bytes), seed 0x${seed.toString(16)}`);
  }
}
