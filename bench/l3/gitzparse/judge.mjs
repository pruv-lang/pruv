// The pinned lines are also checked against the external source before evaluation.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const pinned = {
    "21": "const CHANGE_LIST = 2000;",
    "130": "function refPart(value: string): string {",
    "131": "  return /^[A-Za-z0-9][A-Za-z0-9._-]{0,200}$/.test(value) && !value.includes('..') && !value.endsWith('.lock') && !value.endsWith('.')",
    "132": "    ? value : `h-${createHash('sha256').update(value).digest('hex').slice(0, 24)}`;",
    "133": "}",
    "134": "",
    "135": "function parseNames(bytes: Buffer): string[] {",
    "136": "  const names: string[] = [];",
    "137": "  let start = 0;",
    "138": "  for (let index = 0; index < bytes.length; index += 1) {",
    "139": "    if (bytes[index] !== 0) continue;",
    "140": "    if (index > start) names.push(bytes.toString('utf8', start, index));",
    "141": "    start = index + 1;",
    "142": "  }",
    "143": "  return names;",
    "144": "}",
    "315": "    const parts = result.stdout.toString('utf8').split('\\0').filter(Boolean);",
    "316": "    const list: Array<{ path: string; status: string }> = [];",
    "317": "    for (let index = 0; index + 1 < parts.length; index += 2) list.push({ status: parts[index], path: parts[index + 1] });",
    "318": "    return list;",
    "328": "    const parts = result.stdout.toString('utf8').split('\\0').filter(Boolean);",
    "329": "    const changes: Array<{ path: string; status: string }> = [];",
    "330": "    let overflow = false;",
    "331": "    for (let index = 0; index + 1 < parts.length; index += 2) {",
    "332": "      if (changes.length >= CHANGE_LIST) { overflow = true; break; }",
    "333": "      changes.push({ status: parts[index], path: parts[index + 1] });",
    "334": "    }",
    "335": "    return { changes, overflow };",
    "347": "    const counts = new Map<string, { added: number; removed: number }>();",
    "348": "    for (const entry of result.stdout.toString('utf8').split('\\0')) {",
    "349": "      const match = /^(\\d+|-)\\t(\\d+|-)\\t([\\s\\S]+)$/.exec(entry);",
    "350": "      if (match && match[1] !== '-' && match[2] !== '-') counts.set(match[3], { added: Number(match[1]), removed: Number(match[2]) });",
    "351": "    }",
    "352": "    return counts;",
    "503": "    const tree = new Map<string, TreeEntry>();",
    "504": "    const pattern = withSizes ? /^(\\d+) (\\w+) ([\\da-f]{40,64}) +(\\d+|-)\\t(.*)$/s : /^(\\d+) (\\w+) ([\\da-f]{40,64})()\\t(.*)$/s;",
    "505": "    for (const line of listed.stdout.toString('utf8').split('\\0')) {",
    "506": "      const match = pattern.exec(line);",
    "507": "      if (!match || match[2] !== 'blob') continue;",
    "508": "      tree.set(match[5], { kind: match[1] === '120000' ? 'link' : match[1] === '100755' ? 'exec' : 'file', oid: match[3], ...(withSizes && match[4] !== '-' ? { size: Number(match[4]) } : {}) });",
    "509": "    }",
    "510": "    return tree;"
};

const [copy, seed, random] = process.argv.slice(2);
const lines = readFileSync(join(copy, 'checkpoints.ts'), 'utf8').split(/\r?\n/);
for (const [line, expected] of Object.entries(pinned)) {
    assert.equal(lines[Number(line) - 1], expected, 'checkpoints.ts:' + line);
}
function extract(lo, hi) {
    return lines.slice(lo - 1, hi).join('\n');
}
const source = [
    extract(21, 21),
    extract(130, 144),
    'function snapshots(result) {\n' + extract(315, 318) + '\n}',
    'function direct(result) {\n' + extract(328, 335) + '\n}',
    'function capped(result, CHANGE_LIST) {\n' + extract(328, 335) + '\n}',
    'function numstat(result) {\n' + extract(347, 352) + '\n}',
    'function tree(listed, withSizes) {\n' + extract(503, 510) + '\n}',
    '({CHANGE_LIST, refPart, parseNames, snapshots, direct, capped, numstat, tree})',
].join('\n');
let hashes = 0;
const oracle = runInNewContext(stripTypeScriptTypes(source), {
    createHash: () => {
        hashes++;
        return { update: () => ({ digest: () => '0'.repeat(64) }) };
    },
});

const cases = [];
const NO_CAP = 2 ** 40;
const MAX = (1n << 63n) - 1n;
const encode = (b) => b.toString('hex') || '-';
const ints = (values) => values.length ? values.join(',') : '-';
const comparable = value => JSON.stringify(value);
function add(input, expected, known) {
    cases.push({input, expected, ...(known && {known})});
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
function rawParts(bytes, tail) {
    const zeros = [...bytes.keys()].filter(i => bytes[i] === 0);
    if (tail) zeros.push(bytes.length);
    return zeros.map((end, i) => [i ? zeros[i - 1] + 1 : 0, end])
        .filter(([lo, hi]) => lo < hi);
}
function names(bytes) {
    const spans = rawParts(bytes, false);
    const decoded = spans.map(([lo, hi]) => bytes.toString('utf8', lo, hi));
    assert.equal(comparable(decoded), comparable(oracle.parseNames(bytes)));
    add('names ' + encode(bytes), ints(spans.flat()));
}
function status(bytes, cap) {
    const result = {stdout: bytes};
    const expected = cap === NO_CAP ? {changes: oracle.snapshots(result), overflow: false}
        : cap === oracle.CHANGE_LIST ? oracle.direct(result) : oracle.capped(result, cap);
    const parts = rawParts(bytes, true);
    const pairs = Math.floor(parts.length / 2);
    const spans = parts.slice(0, 2 * Math.min(pairs, cap));
    const decoded = spans.map(([lo, hi]) => bytes.toString('utf8', lo, hi));
    const changes = Array.from({length: decoded.length / 2}, (_, i) =>
        ({status: decoded[2 * i], path: decoded[2 * i + 1]}));
    assert.equal(comparable(changes), comparable(expected.changes));
    assert.equal(expected.overflow, pairs > cap);
    add('status ' + encode(bytes) + ' ' + cap, Number(expected.overflow) + ':' + ints(spans.flat()));
}

function span(text, pos, [lo, hi]) {
    return [pos + Buffer.byteLength(text.slice(0, lo)), pos + Buffer.byteLength(text.slice(0, hi))];
}
function integer(raw) {
    const n = BigInt(raw);
    return n > MAX ? MAX : n;
}
function numberAgrees(n, exact) {
    return Number.isFinite(n) && BigInt(n) === exact;
}
function mapCases(op, raw, withSizes = false) {
    // Offsets address the bytes after the host's single lossy decode.
    const text = raw.toString('utf8');
    const bytes = Buffer.from(text);
    const isTree = op === 'tree';
    const actual = isTree ? oracle.tree({stdout: raw}, withSizes) : oracle.numstat({stdout: raw});
    const rows = new Map();
    let offset = 0;
    for (const record of text.split('\0')) {
        if (isTree) {
            const match = (withSizes ? /^(\d+) (blob) ([0-9a-f]{40,64}) +(\d+|-)\t(.*)$/ds
                : /^(\d+) (blob) ([0-9a-f]{40,64})()\t(.*)$/ds).exec(record);
            if (match) {
                const kind = match[1] === '120000' ? 2 : match[1] === '100755' ? 1 : 0;
                const size = withSizes && match[4] !== '-' ? integer(match[4]) : -1n;
                rows.set(match[5], [kind, ...span(record, offset, match.indices[3]), size,
                    ...span(record, offset, match.indices[5])]);
            }
        } else {
            const match = /^([0-9]+)\t([0-9]+)\t(.+)$/ds.exec(record);
            if (match) rows.set(match[3], [integer(match[1]), integer(match[2]),
                ...span(record, offset, match.indices[3])]);
        }
        offset += Buffer.byteLength(record) + 1;
    }
    assert.deepEqual([...rows.keys()], [...actual.keys()]);
    let known = false;
    for (const [path, row] of rows) {
        const value = actual.get(path);
        if (isTree) {
            const [kind, lo, hi, size] = row;
            assert.equal(value.kind, ['file', 'exec', 'link'][kind]);
            assert.equal(value.oid, bytes.toString('utf8', lo, hi));
            assert.equal(value.size === undefined, size === -1n);
            if (size !== -1n && !numberAgrees(value.size, size)) known = true;
        } else if (!numberAgrees(value.added, row[0]) || !numberAgrees(value.removed, row[1])) {
            known = true;
        }
    }
    add(op + ' ' + encode(bytes) + (isTree ? ' ' + Number(withSizes) : ''),
        ints([...rows.values()].flat()), known && 'KD-1');
}
const num = input => mapCases('numstat', Buffer.from(input));
const tree = (input, sizes) => mapCases('tree', Buffer.from(input), sizes);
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
num([...Buffer.from('1\t2\t'), 255, 0, ...Buffer.from('3\t4\t\uFFFD')]);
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
process.stdout.write(JSON.stringify(cases));
