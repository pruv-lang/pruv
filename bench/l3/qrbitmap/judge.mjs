import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const pin = 'f6ea7f964f9a016a39715027a4406d667bcb9eba';
const source = 'src/desktop/browser/qr-read.ts';
const hash = 'd76da022f4e6abdae92c0b9c41385f696113bf540864d06c989054a32700c73d';
const [copy = '', seedText = '257005', countText = '20000', runner = ''] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, source)) : execFileSync(
    'git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', pin + ':' + source]
);
assert.equal(createHash('sha256').update(blob).digest('hex'), hash);
const lines = blob.toString('utf8').split('\n');
const maxSide = new Function(lines[28] + '\nreturn MAX_SIDE;')();
assert.equal(maxSide, 1600);
const body = lines.slice(105, 116).join('\n');

function compile(text) {
    return new Function('target', 'width', 'height', 'decode', 'run', text);
}

function calculate(convert, { bitmap, width, height }) {
    const run = Symbol();
    let transfers = 0;
    const outcome = convert({ toBitmap: () => bitmap }, width, height,
        (observedRun, rgba, observedWidth, observedHeight) => {
            assert.equal(observedRun, run);
            assert.equal(observedWidth, width);
            assert.equal(observedHeight, height);
            assert.ok(rgba instanceof Uint8ClampedArray);
            assert.notEqual(rgba.buffer, bitmap.buffer);
            transfers++;
            return Buffer.from(rgba.buffer, rgba.byteOffset, rgba.byteLength);
        }, run);
    if (width === 0 || height === 0 || bitmap.length < width * height * 4) {
        assert.deepEqual(outcome, { ok: false, reason: 'failed' });
        assert.equal(transfers, 0);
        return null;
    }
    assert.equal(transfers, 1);
    return outcome;
}

let state = Number(seedText) >>> 0;
function random() {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return state;
}
function sample(width, height, tail) {
    const bitmap = Buffer.allocUnsafe(width * height * 4 + tail);
    for (let i = 0; i < bitmap.length; i++) bitmap[i] = random() >>> 24;
    return { width, height, bitmap };
}

const fixed = [
    { width: 1, height: 1, bitmap: Buffer.from([2, 17, 231, 89]) },
    { width: 2, height: 2, bitmap: Buffer.from([
        1, 2, 3, 4, 5, 6, 7, 0,
        89, 64, 43, 22, 255, 7, 4, 0,
    ]) },
    { width: 1, height: 1, bitmap: Buffer.from([25, 56, 99, 0, 17, 19, 23]) },
    sample(1, 2, 0),
    sample(1, 2, 63),
    sample(maxSide, 1, 0),
    sample(1, maxSide, 31),
    sample(maxSide, maxSide, 9),
    sample(2, 2, -1),
    sample(0, 4, 8),
    sample(3, 0, 0),
];

const original = compile(body);
const fixedExpected = fixed.map(item => calculate(original, item));
assert.deepEqual(fixedExpected[0], Buffer.from([231, 17, 2, 89]));
assert.deepEqual(fixedExpected[1], Buffer.from([
    3, 2, 1, 4, 7, 6, 5, 0, 43, 64, 89, 22, 4, 7, 255, 0,
]));
assert.deepEqual(fixedExpected[2], Buffer.from([99, 56, 25, 0]));

for (const [name, replacements] of [
    ['omitted swap', [['rgba[at] = bitmap[at + 2]', 'rgba[at] = bitmap[at]'],
        ['rgba[at + 2] = bitmap[at]', 'rgba[at + 2] = bitmap[at + 2]']]],
    ['alpha overwrite', [['rgba[at + 3] = bitmap[at + 3]', 'rgba[at + 3] = bitmap[at + 1]']]],
    ['surplus copy', [['new Uint8ClampedArray(width * height * 4)', 'new Uint8ClampedArray(bitmap.length)']]],
]) {
    let altered = body;
    for (const [from, to] of replacements) {
        assert.equal(altered.split(from).length, 2);
        altered = altered.replace(from, to);
    }
    const mutant = compile(altered);
    const witness = fixed.findIndex((item, i) => fixedExpected[i] &&
        !calculate(mutant, item).equals(fixedExpected[i]));
    assert.ok(witness >= 0, name);
    console.log(`mutant killed: ${name} at fixed row ${witness}`);
}

const frames = [];
const fixtureHash = createHash('sha256');
function record(item, result) {
    const { width, height, bitmap } = item;
    if (result) assert.equal(result.length, width * height * 4);
    const header = Buffer.alloc(16);
    header.writeUInt32LE(width, 0);
    header.writeUInt32LE(height, 4);
    header.writeUInt32LE(bitmap.length, 8);
    header.writeUInt32LE(result?.length ?? 0, 12);
    for (const bytes of result ? [header, bitmap, result] : [header, bitmap]) {
        fixtureHash.update(bytes);
        if (runner) frames.push(bytes);
    }
}

for (const item of fixed) {
    const before = Buffer.from(item.bitmap);
    const result = calculate(original, item);
    assert.deepEqual(item.bitmap, before);
    record(item, result);
}
const count = Number(countText);
for (let i = 0; i < count; i++) {
    const width = 1 + (random() >>> 16) % 21;
    const height = 1 + (random() >>> 16) % 17;
    const tail = (random() >>> 16) % 65;
    const item = sample(width, height, tail);
    const before = Buffer.from(item.bitmap);
    const result = calculate(original, item);
    assert.deepEqual(item.bitmap, before);
    record(item, result);
}
console.log(`pin: ${pin} ${source} ${hash}; ${copy ? 'copy' : 'Git'}`);
console.log(`seed ${seedText}; ${fixed.length} fixed + ${count} seeded; fixture SHA-256: ${fixtureHash.digest('hex')}`);
if (runner) {
    const result = spawnSync(runner, { input: Buffer.concat(frames), stdio: ['pipe', 'inherit', 'inherit'] });
    if (result.error) throw result.error;
    assert.equal(result.status, 0);
}
