// The judged Lair ranges are read from the copy and checked by sha256 before they are evaluated.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

// src/backend/checkpoints.ts at 8bd72631: [first line, last line, sha256 of the lines joined by LF]
const RANGES = {
    changeList: [21, 21, '8939e57e5de5030e655d249daf0b1d244544bf6e34d34cc5f5dbd5a04539eade'],
    refPart: [130, 133, '96184005bf1fc7f01189f7445de55f152ffc7922cf34d00cffb167ee94324ba9'],
    parseNames: [135, 144, 'cf942d32a8ab9b06ffce84d4704874edf8938bfc06e785ffa4fc19265c6e1b67'],
    snapshotPairs: [315, 318, '379ca15f98d466eaf5c424dde9f0bd43cf74c42d72fc2c8be0fbbe7558dc2555'],
    cappedPairs: [328, 335, 'e5973bfe4479a344a23c91375f7154d82026dc58a9d6868fd79de4e3746cdfb3'],
    numstat: [347, 352, '1b27d63c8a3317459a11f67416ef965f881ccb825c2882e1dc1d1cb33b90f931'],
    tree: [503, 510, '06e3f556d4e0d6f7b494dbf7a1950229e7e43c5c871ecfd4605785fe979175f3'],
};

const [copy, seed, random] = process.argv.slice(2);
const lines = readFileSync(join(copy, 'src/backend/checkpoints.ts'), 'utf8').split(/\r?\n/);
const text = {};
for (const [name, [lo, hi, sha]] of Object.entries(RANGES)) {
    text[name] = lines.slice(lo - 1, hi).join('\n');
    assert.equal(createHash('sha256').update(text[name]).digest('hex'), sha, 'checkpoints.ts range ' + name);
}
function edit(source, pattern, replacement, hits) {
    assert.equal((source.match(pattern) || []).length, hits, 'hits of ' + pattern);
    return source.replace(pattern, replacement);
}
let source = [
    text.changeList,
    text.refPart,
    text.parseNames,
    'function snapshots(result) {\n' + text.snapshotPairs + '\n}',
    'function direct(result) {\n' + text.cappedPairs + '\n}',
    'function capped(result, CHANGE_LIST) {\n' + text.cappedPairs + '\n}',
    'function numstat(result) {\n' + text.numstat + '\n}',
    'function tree(listed, withSizes) {\n' + text.tree + '\n}',
    '({CHANGE_LIST, refPart, parseNames, snapshots, direct, capped, numstat, tree})',
].join('\n');
// Type stripping.
source = edit(source, /: Array<[^=]*>(?= =)/g, '', 3);
source = edit(source, /new Map<[^()]*>\(/g, 'new Map(', 2);
source = edit(source, /: (?:string|Buffer)(?:\[\])?(?=[),={ ])/g, '', 5);

let hashes = 0;
const stubs = {
    createHash: () => {
        hashes++;
        return { update: () => ({ digest: () => '0'.repeat(64) }) };
    },
};
const oracle = runInNewContext(source, { ...stubs });
const MAX = (1n << 63n) - 1n;
// README KD-1: the same text with exact integers that stop at i64::MAX.
const spec = runInNewContext(edit(source, /\bNumber\(/g, 'exact(', 3), {
    ...stubs,
    exact: raw => (BigInt(raw) > MAX ? MAX : BigInt(raw)),
});

const cases = [];
let fixed = false;
const NO_CAP = 2 ** 40;
const encode = (b) => b.toString('hex') || '-';
const hex = value => 'x' + Buffer.from(value).toString('hex');
const list = items => items.length ? items.join(',') : '-';
function add(input, expected, known) {
    cases.push({input, expected, ...(known && {known}), ...(fixed && {fixed})});
}

function changeList() {
    add('change-list', String(oracle.CHANGE_LIST));
}
function refPart(value) {
    hashes = 0;
    const result = oracle.refPart(value);
    if (!hashes) assert.equal(result, value);
    assert.ok(hashes <= 1);
    add('ref ' + encode(Buffer.from(value)), String(Number(!hashes)));
}
function names(bytes) {
    add('names ' + encode(bytes), list([...oracle.parseNames(bytes)].map(hex)));
}
function status(bytes, cap) {
    const result = {stdout: bytes};
    const expected = cap === NO_CAP ? {changes: oracle.snapshots(result), overflow: false}
        : cap === oracle.CHANGE_LIST ? oracle.direct(result) : oracle.capped(result, cap);
    add('status ' + encode(bytes) + ' ' + (cap === NO_CAP ? 'n' : cap), Number(expected.overflow) + ':'
        + list([...expected.changes].map(c => hex(c.status) + ',' + hex(c.path))));
}
const differs = (number, exact) => !Number.isFinite(number) || BigInt(number) !== exact;
function numstat(raw) {
    const original = oracle.numstat({stdout: raw});
    const rows = [...spec.numstat({stdout: raw})];
    assert.deepEqual(rows.map(([path]) => path), [...original.keys()]);
    const known = rows.some(([path, v]) => differs(original.get(path).added, v.added)
        || differs(original.get(path).removed, v.removed));
    add('numstat ' + encode(raw), list(rows.map(([path, v]) => [hex(path), v.added, v.removed].join(','))),
        known && 'KD-1');
}
function treeCase(raw, sizes) {
    const original = oracle.tree({stdout: raw}, sizes);
    const rows = [...spec.tree({stdout: raw}, sizes)];
    assert.deepEqual(rows.map(([path]) => path), [...original.keys()]);
    const known = rows.some(([path, v]) => v.size !== undefined && differs(original.get(path).size, v.size));
    add('tree ' + encode(raw) + ' ' + Number(sizes), list(rows.map(([path, v]) =>
        [hex(path), v.kind, hex(v.oid), v.size === undefined ? 'n' : v.size].join(','))), known && 'KD-1');
}
const num = input => numstat(Buffer.from(input));
const tree = (input, sizes) => treeCase(Buffer.from(input), sizes);
const oid = 'a1'.repeat(20);
const treeEntry = (mode, type, hash, size, path) =>
    mode + ' ' + type + ' ' + hash + size + '\t' + path;

changeList();
for (const value of ['', 'a', 'Z', '9', '.', '_x', 'a._-Z9', '한', 'a😀', 'a\n',
    'a\0b', 'a..b', 'a._b', 'a.b', 'a.', 'a.lock', 'a.LOCK', 'a.lockx', 'a.lock.b',
    'a'.repeat(200), 'a'.repeat(201), 'a'.repeat(202), 'a'.repeat(196) + '.lock']) refPart(value);
for (const bytes of ['', '\0', 'a', 'a\0', 'a\0b', '\0a\0\0x', 'AA\0bbb\0long\0path',
    'aa\0\0한😀\0b\0\0x\0odd', [0xff, 0, 0xf0, 0x9f, 0, 0, 0x82]]) {
    const buffer = Buffer.from(bytes);
    names(buffer);
    for (const cap of [0, 1, 2, NO_CAP, oracle.CHANGE_LIST]) status(buffer, cap);
}
for (const n of [1999, 2000, 2001]) {
    for (const tail of ['', 'odd', '\0\0extra\0path']) {
        const bytes = Buffer.from('M\0p\0'.repeat(n) + tail);
        status(bytes, oracle.CHANGE_LIST);
        status(bytes, NO_CAP);
    }
}
for (const input of ['', '0\t0\tx', '1\t2\tx\0-\t2\tx\0' , '9\t8\tx\0' + '1\t2\ty\0' + '3\t4\tx',
    '1\t2\t한\n\t😀\0\0' + '1\t2\t', '0\t-\tx\0-\t0\ty', '+1\t2\tx\0١\t2\tx', '00\t01\ty',
    '1\t2\t\n', '9007199254740993\t9007199254740991\tx',
    '9223372036854775807\t9223372036854775808\tx', '9'.repeat(330) + '\t0\tx']) num(input);
numstat(Buffer.from([...Buffer.from('1\t2\t'), 255, 0, ...Buffer.from('3\t4\t\uFFFD')]));
for (const sizes of [false, true]) {
    const size = sizes ? '  12' : '';
    tree('', sizes);
    for (const n of [39, 40, 41, 63, 64, 65]) tree(treeEntry('100755', 'blob', 'a'.repeat(n), size, ''), sizes);
    for (const mode of ['100644', '120000', '100755', '0100755', '', ' 100755', '03']) {
        tree(treeEntry(mode, 'blob', oid, size, '한\t😀\n'), sizes);
    }
    for (const [type, hash] of [['tree', oid], ['Blob', oid], ['blob ', oid], ['blob', oid.toUpperCase()]]) {
        tree(treeEntry('100755', type, hash, size, 'p'), sizes);
    }
    tree([treeEntry('100644', 'blob', oid, size, ''), treeEntry('100755', 'blob', oid, size, 'z'),
        treeEntry('120000', 'blob', 'f'.repeat(64), size, '')].join('\0'), sizes);
}
for (const size of [' -', ' 0', ' 0007', ' 9007199254740993', ' 9223372036854775807',
    ' 9223372036854775808', ' ' + '9'.repeat(330), '', '  ', ' +1', ' -1', ' 2 ']) {
    tree(treeEntry('120000', 'blob', oid, size, ''), true);
}

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const sample = values => values[pick(values.length)];
const paths = ['', '한글', 'a', '😀\t\n', '/', '\uFFFD', 'x\ny', 'e\u0301', 'é'];
const counts = ['0', '123', '9'.repeat(20), '', '-', 'x', '07', '9007199254740993'];
for (let i = 0; i < Number(random); i++) {
    const path = sample(paths);
    refPart(sample(['', 'x', '1.a', '.', 'z.lock', 'z..']) + path + sample(['', '.lock', 'abc', '.']));
    const bytes = Buffer.from(Array.from({length: pick(80)}, () => pick(3) ? pick(256) : 0));
    names(bytes);
    status(bytes, sample([0, 1, 3, 20, NO_CAP]));
    num(Array.from({length: pick(12)}, () => [sample(counts), sample(counts), sample(paths)].join('\t')).join('\0'));
    const sizes = pick(2) === 1;
    tree(Array.from({length: pick(12)}, () => treeEntry(sample(['100755', '120000', '100644', '0']),
        sample(['blob', 'blob', 'blob', 'tree', 'Blob']), sample([oid, '0'.repeat(64), 'x'.repeat(40)]),
        sizes ? ' '.repeat(pick(4)) + sample(counts) : '', sample(paths))).join('\0'), sizes);
}
// Fixed edge cases, counted apart from the generated ones.
fixed = true;
function every(bytes) {
    names(bytes);
    for (const cap of [NO_CAP, oracle.CHANGE_LIST]) status(bytes, cap);
    numstat(bytes);
    for (const sizes of [false, true]) treeCase(bytes, sizes);
}
every(Buffer.from(''));
every(Buffer.from('\0'));
every(Buffer.from('M\0a\0A\0tail'));
every(Buffer.from('M\0a\0D\0'));
for (const n of [oracle.CHANGE_LIST, oracle.CHANGE_LIST + 1]) {
    for (const cap of [oracle.CHANGE_LIST, NO_CAP]) status(Buffer.from('M\0p\0'.repeat(n)), cap);
}
num('1\t2\tsame\0' + '3\t4\tother\0' + '5\t6\tsame\0');
for (const sizes of [false, true]) {
    const size = sizes ? ' 12' : '';
    tree([treeEntry('100644', 'blob', oid, size, 'same'), treeEntry('100644', 'blob', oid, size, 'other'),
        treeEntry('120000', 'blob', 'b'.repeat(64), sizes ? ' 7' : '', 'same')].join('\0') + '\0', sizes);
    tree(treeEntry('100644', 'blob', oid, ' -', 'dash') + '\0', sizes);
    tree(['100644', '100755', '120000'].map(mode => treeEntry(mode, 'blob', oid, size, mode)).join('\0')
        + '\0' + treeEntry('040000', 'tree', oid, sizes ? ' -' : '', 'dir') + '\0', sizes);
}
// A 2-byte and a 3-byte sequence cut right before a NUL, and an invalid byte inside a name.
for (const cut of [[0xc3], [0xed, 0x95], [0xff, 0x62]]) {
    const name = Buffer.from([0x61, ...cut]);
    const nul = Buffer.from([0]);
    names(Buffer.concat([name, nul, name, nul]));
    status(Buffer.concat([Buffer.from('M\0'), name, nul, name, nul, name, nul]), NO_CAP);
    numstat(Buffer.concat([Buffer.from('1\t2\t'), name, nul]));
    treeCase(Buffer.concat([Buffer.from(treeEntry('100644', 'blob', oid, ' 3', '')), name, nul]), true);
}
process.stdout.write(JSON.stringify(cases));
