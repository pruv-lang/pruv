import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const path = 'src/desktop/theme/remote-assets.ts';
const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const sha256 = 'fb28573f9178c2d742dd31fc86e7f47fd6e6b7749ffaac1972ef251014566f4b';
const [mode, seedText, countText, copy] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, path)) : execFileSync(
  'git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`],
);
assert.equal(createHash('sha256').update(blob).digest('hex'), sha256);
const lines = blob.toString('utf8').split('\n');
const writtenLine = lines[58].trim();
const guardLine = lines[60].trim();
assert.match(writtenLine, /^const written = /);
const cut = /^if \(written > room \|\| (.+) !== written\) return /.exec(guardLine);
assert.ok(cut);
const expectedLength = new Function('answer', `return ${cut[1]};`);
const originalGuard = new Function('answer', 'room', 'bytes', 'offset', `
  ${writtenLine}
  ${guardLine}
  return { ok: true };
`);
const writeOnly = new Function('answer', 'room', 'bytes', 'offset', `${writtenLine} return written;`);

let state = Number(seedText) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state ^ (state >>> 16);
}
function pick(n) {
  return (next() >>> 0) % n;
}
const fixed = [
  ['empty', ''], ['one', 'A'], ['two', 'AA'], ['three', 'AAA'], ['four', 'AAAA'],
  ['mod-one', 'AAAAA'], ['mod-two', 'AAAAAA'], ['mod-three', 'AAAAAAA'],
  ['single-padding', 'TWE='], ['double-padding', 'TQ=='], ['triple-padding', '==='],
  ['all-padding', '===='], ['misplaced-padding', 'T=WE'], ['excess-padding', 'TQ===='],
  ['newline', 'TQ==\n'], ['whitespace', ' T Q = = '], ['crlf', 'AAAA\r\n'],
  ['url-safe', '_-A='], ['nul', 'AA\0A'], ['bmp', 'é界漢'], ['bmp-suffix', '界=='],
  ['astral', 'A😀=='], ['astral-boundary', 'AA😀'], ['mixed', '😀éA𐀀='],
  ['long-valid', Buffer.alloc(32768, 0x61).toString('base64')],
  ['long-malformed', 'AAAé😀='.repeat(6000) + '==='],
];
const alphabet = [...'ABba9_-/+= \n\t\0é界😀𐀀'];
const cases = fixed.slice();
for (let index = 0; index < Number(countText); index++) {
  const size = pick(index % 40 === 0 ? 1024 : 65);
  let data;
  if (index % 3 === 0) {
    data = Buffer.from(Array.from({ length: size }, () => pick(256))).toString('base64');
  } else {
    data = Array.from({ length: size }, () => alphabet[pick(alphabet.length)]).join('');
    data += ['', '=', '==', '==='][pick(4)];
  }
  cases.push([`seeded-${index}`, data]);
}

if (mode === 'fixtures') {
  console.log(JSON.stringify(cases.map(([name, data]) => ({
    name, input: Buffer.from(data).toString('hex'), expected: expectedLength({ data }),
  }))));
} else if (mode === 'guard') {
  const values = readFileSync(0, 'utf8').trimEnd().split('\n').map(Number);
  assert.equal(values.length, cases.length);
  let checked = 0;
  for (const [index, [name, data]] of cases.entries()) {
    const answer = { data };
    const exact = expectedLength(answer);
    for (const room of new Set([exact, Math.max(0, exact - 1)])) {
      const offset = 3;
      const bytes = Buffer.alloc(offset + room);
      const original = originalGuard(answer, room, bytes, offset);
      const written = writeOnly(answer, room, Buffer.alloc(offset + room), offset);
      const rejected = written > room || values[index] !== written;
      assert.equal(rejected, !original.ok, `${name}: room ${room}`);
      if (room < exact || ['one', 'triple-padding', 'newline'].includes(name)) {
        assert.equal(original.code, 'bad-request', name);
      } else if (['empty', 'single-padding', 'double-padding', 'long-valid'].includes(name)) {
        assert.equal(original.ok, true, name);
      }
      checked++;
    }
  }
  console.log(`Node Buffer.write guard: ${checked} exact/short comparisons, 0 differences`);
} else {
  throw new Error(`unknown judge mode: ${mode}`);
}
