import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const revision = '3ecb85021f435c41d8a8c5bc25848120702037f6';
const sourcePath = 'src/desktop/browser/step-op-label.ts';
const sha256 = '23a494e2ef4a748a9e9b1699bfd102df3d8d72a17d595c31993f28e0bae74497';

const [mode, location, seedArg, randomArg] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
const source = mode === 'git'
    ? execFileSync('git', ['-C', location, 'show', `${revision}:${sourcePath}`])
    : readFileSync(join(location, sourcePath));
assert.equal(createHash('sha256').update(source).digest('hex'), sha256, 'full Lair source hash');
const line = source.toString('utf8').split('\n')[21];
const expression = line.match(/^\s*const length = (.+);$/)?.[1];
assert(expression, 'type-action count expression on line 22');
const count = new Function('action', `return (${expression});`);

const fixed = [
    ['empty', '', 0],
    ['ascii', 'Type this!', 10],
    ['ascii-controls', '\0\t\r\n\x7f', 5],
    ['two-byte', 'éπ', 2],
    ['three-byte', '한中', 2],
    ['astral', '😀', 1],
    ['astral-pair', '😀𝄞', 2],
    ['combining', 'e\u0301', 2],
    ['combining-only', '\u0301\u0327', 2],
    ['zwj', '👩\u200d💻', 3],
    ['variation-selector', '✈\ufe0f', 2],
    ['astral-variation-selector', '木\u{e0100}', 2],
    ['regional-indicators', '🇰🇷', 2],
    ['skin-tone', '👍🏽', 2],
    ['encoding-edges', '\x7f\u0080\u07ff\u0800\ud7ff\ue000\uffff\u{10000}\u{10ffff}', 9],
    ['long-mixed', 'Aé한😀e\u0301👩\u200d💻✈\ufe0f'.repeat(8192), 11 * 8192],
];

const adapter = [
    ['missing', {}],
    ['undefined', { text: undefined }],
    ['null', { text: null }],
    ['number', { text: 123 }],
    ['boolean', { text: true }],
    ['array', { text: ['😀'] }],
    ['object', { text: { text: 'a' } }],
    ['boxed-string', { text: new String('a') }],
];
for (const [name, action] of adapter) {
    assert.equal(count(action), 0, name);
}
const excluded = [
    ['lone-high-surrogate', '\ud800', 1],
    ['lone-low-surrogate', '\udc00', 1],
    ['embedded-lone-surrogates', '\ud800A\udc00', 3],
];
for (const [name, text, expected] of excluded) {
    assert.equal(count({ text }), expected, name);
}

function caseOf(name, text, exact) {
    const expected = count({ text });
    assert.equal(expected, exact, name);
    const bytes = Buffer.from(text, 'utf8');
    assert.equal(bytes.toString('utf8'), text, name);
    assert(expected <= bytes.length, name);
    assert.equal(expected === 0, bytes.length === 0, name);
    return [name, bytes.toString('hex'), expected];
}
const cases = fixed.map(([name, text, exact]) => caseOf(name, text, exact));

// xorshift32. Mix full-range scalars with fragments that exercise segmentation
// and use the number of scalars constructed as a second expected count.
let state = Number(seedArg);
assert(Number.isInteger(state) && state > 0 && state <= 0xffffffff);
const generated = Number(randomArg);
assert(Number.isSafeInteger(generated) && generated >= 0);
function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const fragments = [
    ['a', 1], ['\0', 1], ['🦊', 1], ['é', 1], ['\u0301', 1],
    ['e\u0301', 2], ['👩\u200d💻', 3], ['✈\ufe0f', 2], ['\r\n', 2],
];
for (let i = 0; i < generated; i++) {
    let text = '';
    let exact = 0;
    const length = next() % (i % 1024 === 0 ? 1024 : 80);
    for (let j = 0; j < length; j++) {
        if (next() % 3 === 0) {
            const [fragment, size] = fragments[next() % fragments.length];
            text += fragment;
            exact += size;
        } else {
            const cp = next() % (0x110000 - 0x800);
            text += String.fromCodePoint(cp < 0xd800 ? cp : cp + 0x800);
            exact += 1;
        }
    }
    cases.push(caseOf(`generated-${i}`, text, exact));
}

// Executable alternative definitions of the count. Fixed witnesses should
// distinguish each from the pinned expression without relying on the seed.
const segmenter = new Intl.Segmenter('en', { granularity: 'grapheme' });
const mutants = [
    ['utf16-length', text => text.length],
    ['utf8-length', text => Buffer.byteLength(text, 'utf8')],
    ['grapheme-count', text => Array.from(segmenter.segment(text)).length],
].map(([name, mutate]) => {
    for (const [witness, text, expected] of fixed) {
        const actual = mutate(text);
        if (actual !== expected) return [name, witness, expected, actual];
    }
    throw new Error(`mutant survived: ${name}`);
});

console.log(JSON.stringify({
    revision, sourcePath, sha256, cases, generated, mutants,
    fixed: fixed.length, adapter: adapter.map(([name]) => name),
    excluded: excluded.map(([name, , expected]) => [name, expected]),
}));
