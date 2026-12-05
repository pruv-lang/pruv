// Node oracle: executes the exact pinned Lair voice-gate lines.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const expected = `const WINDOW = 17;
const NEEDED = 10;
export function newVoiceGate(): VoiceGate {
  return { spoken: new Uint8Array(WINDOW), at: 0, count: 0 };
}
export function resetVoiceGate(g: VoiceGate): void {
  g.spoken.fill(0);
  g.at = 0;
  g.count = 0;
}
export function feedVoiceGate(g: VoiceGate, voiced: boolean): boolean {
  const value = voiced ? 1 : 0;
  g.count += value - g.spoken[g.at];
  g.spoken[g.at] = value;
  g.at = g.at + 1 === WINDOW ? 0 : g.at + 1;
  return g.count >= NEEDED;
}`.split('\n');
const [copy, input] = process.argv.slice(2);
const source = readFileSync(join(copy, 'src/renderer/voice-gate.ts'), 'utf8').split('\n');
const numbers = [[5, 6], [20, 22], [24, 28], [31, 37]]
    .flatMap(([first, last]) => Array.from({ length: last - first + 1 }, (_, i) => first + i));
assert.equal(numbers.length, expected.length);
const lines = numbers.map((line, i) => {
    assert.equal(source[line - 1], expected[i], `Lair voice-gate.ts:${line}`);
    return source[line - 1].replace(/^export /, '');
});
const { newVoiceGate, resetVoiceGate, feedVoiceGate } = runInNewContext(
    stripTypeScriptTypes(lines.join('\n') + '\n;({ newVoiceGate, resetVoiceGate, feedVoiceGate })')
);

// S ops: '1' / '0' feed one frame, 'R' reset. After each op: result (feed only), at, count, ring.
// W frames: indices where feed returns true on a fresh gate.
for (const [op, text] of JSON.parse(readFileSync(input, 'utf8'))) {
    const g = newVoiceGate();
    const answer = [];
    if (op === 'S') {
        for (const c of text) {
            let head = '-';
            if (c === 'R') resetVoiceGate(g);
            else head = String(+feedVoiceGate(g, c === '1'));
            answer.push(`${head},${g.at},${g.count},${Array.from(g.spoken).join('')}`);
        }
    } else {
        assert.equal(op, 'W');
        [...text].forEach((c, i) => { if (feedVoiceGate(g, c === '1')) answer.push(i); });
    }
    console.log(JSON.stringify([answer.join(' '), `${op}|${text}`]));
}
