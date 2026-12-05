import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, rounds] = process.argv.slice(2);
// One SHA-256 per selected line from Lair 8bd72631, including the kind constant.
const selections = [
    ['src/shared/release-notes.ts', [[25, 25]]],
    ['src/renderer/release-notes-view.ts', [[32, 34], [37, 40], [42, 44], [47, 53],
        [56, 59], [61, 64], [204, 218]]],
];
const hashes = `
9e8eb13735eae8079de3d8ca225af117be4a9221d902e4affe83ef82226d3687
7d7cf0d2c0816fd28cf58298c27136436f0af3a13bac21d8c64a77647687cf6e
cc926481be638173f88f5fe6a6658ba294aa22a1633f62ba1bd067b8e4f69b30
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
75534964239d95863c294176c0fda083dc0047e41361ca775a52f5956b2d54ef
5262a3f180317ecaded9fb99f0177c82aaa26d10385a6e4256c66a046092b439
c10495083c50a215db36de38b0714acbb37020a4c630c6d1fb8635f0ee3aefec
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
642d25ba4488989d6e396c5c5f79a70be7fe81e52145191e6b70426280f73126
efba1d00085b72734aab2d78c9e6a000f20ee033eef98384064c313f15614a68
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
591aac3b7d906378c3424717a20f9c593a4387ae34809b355d2bc3dd80485973
717b4c23780814c4851c0bd8e0adc06f5c7cc2ae00a19307ac1a91b5fbef5142
d986c4cf4f4e371fda93a2bf0e570b22e48f094017d88ab4951a0e93bf5f12a2
a137cbbf13e8beab9f6a32aae38bad0ca581eb0801ffa44287dde3b9fd9fdd97
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
ce17f54a251a00065e9036d71d38ab4f45dd8922dcdc5edf1c04b0b7e6af877b
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
d3ce250af7c99f8e85dc2629c56db97ce3185a67bbadc6a8cd09cde547d20cfd
33da72a22e8ad744dd1dbed78b79d18b962cb406f7e13b35711ad8cb45a46df4
0c05de03ed1e938c6857ada31e49fd644e8cc6b589b99e09630eba056d27da7d
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
9338b610c19dfb5b3e82119a38cce49cfef5004a4c42572c9330216ecc5a17a8
70e90aa18dbb2dfb71391f428ce03981fe039cf6e102869e8666a2a451857d6b
df0bfe87b3c0c07ad0d196474e136cf048a195c1f4cf42fdf4866c7309f4677a
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
f343c5ba922b74fea54c70b92e25d4fb38c01f1986e83d76b0929565e06a73fd
09feb5ef8e11a0edc64a5b03da47a9cbd3d86dd8e4836bbf497e3e69d1678805
2a69f3c6854fd93b80a574e97704ad70f6987c6a21d3dc0d194763e527ebcad5
e093f8f8415e0d6a4637a99f588b2af2226b769f9fd3e1804d069e8d200314d0
1bab36cd793f3c26d4df0fc47a3935ef114c1fa162d5ec8761ed250bf4de9b16
4b21395c92a6ed7c64523bbc4c5e83bae91a8fb83635160c4689e15b20d6ee67
a6dc48aac2fcc09257190e72646991e64a920c88eeb9037a2a9cba3b10006c6e
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
e3cf1f64e57a17ecd2236e291bcee0d4092e896685675a83f6e1b3efd31b0848
892f0328f400323983b1bebbb9913a10c228c10dcfe4c8f95f105f33160fb6eb
cc96c1d27e0640fff4d6daeae6fd9b7042ad155535d6186dfc25fbf44219655d
80b6501b4b27b90d073ed848dca41d76ea3cfbf0cff566e9e176ed9a5dcf3180
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
8ad1936cb616fb2be49ce52bb27394bfcda46c2a3079d553a338c0e15add506c
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`.trim().split(/\s+/);
let lineIndex = 0;
const [constant, sorted, item, sections, plain, parse, compare, history] =
    selections.flatMap(([file, ranges]) => {
        const lines = readFileSync(join(copy, file), 'utf8').split('\n');
        return ranges.map(([first, last]) => lines.slice(first - 1, last).map((line, i) => {
            assert.equal(createHash('sha256').update(line).digest('hex'), hashes[lineIndex++],
                `Pinned source changed at ${file}:${first + i}`);
            return line;
        }).join('\n'));
    });
assert.equal(lineIndex, hashes.length);

const ts = [constant.replace(/^export /, ''), sorted.replace(/^export /, ''), item,
    sections, plain, parse, compare,
    'function bindHistory(parseVersion: typeof parseVersion) {', history,
    'return historyEntries; }',
    'return { RELEASE_NOTE_KIND_ORDER, sortedReleaseItems, plainText, parseVersion, compareVersions, bindHistory };'
].join('\n');
let context;
const keys = ['notice', 'new', 'improved', 'fixed'];
const kindKeys = Object.fromEntries(keys.map((key, i) => [key, i]));
const lair = new Function('uiLanguage', 'spText', 'KIND_KEY', 'knownVersions', 'sources',
    'return ' + stripTypeScriptTypes('(function() {\n' + ts + '\n})') + '()')(
    () => context.english ? 'en' : 'ko', i => context.names[i], kindKeys,
    () => context.known, new Proxy({}, { get: (_, key) => context.sources[key] }));
assert.deepEqual(lair.RELEASE_NOTE_KIND_ORDER, keys);

const versionPattern = /^([0-9]+)\.([0-9]+)\.([0-9]+)$/;
const bigParse = text => versionPattern.exec(text ?? '')?.slice(1).map(BigInt) ?? null;
const actualHistory = lair.bindHistory(lair.parseVersion);
const exactHistory = lair.bindHistory(bigParse);
const cases = [];
function hex(s) { return Buffer.from(s).toString('hex'); }
function word(s) { return hex(s) || '-'; }
function vec(values) { return 'v' + values.map(value => word(String(value))).join(','); }
function add(label, fields, expected, pinned = expected) {
    cases.push({ label, input: fields.join(' '), expected: String(expected), pinned: String(pinned) });
}
function sorting(kinds) {
    const items = kinds.map((kind, i) => ({ kind: keys[kind], i }));
    add('kind order and stability', ['S', vec(kinds)], lair.sortedReleaseItems(items).map(item => item.i));
}
const names = ['알림', 'New', '향상', 'Fixed'];
function plainCase(label, kinds, ko, en, english, version = '1.2.3', date = '') {
    context = { english, names };
    const items = kinds.map((kind, i) => ({ kind: keys[kind], ko: ko[i], en: en[i] }));
    add(label, ['T', word(version), word(date), vec(kinds), vec(ko), vec(en), +english, vec(names)],
        hex(lair.plainText({ version, date, items })));
}
function parseCase(text) {
    const match = versionPattern.exec(text);
    assert.equal(Boolean(match), Boolean(lair.parseVersion(text)));
    add('version grammar', ['P', word(text)], match ? [1, match[1].length,
        match[1].length + match[2].length + 1] : [0, 0, 0]);
}
function comparison(a, b) {
    const compareWith = parse => {
        const x = parse(a), y = parse(b);
        return x && y ? lair.compareVersions(x, y) : 2;
    };
    add('version comparison', ['C', word(a), word(b)], compareWith(bigParse), compareWith(lair.parseVersion));
}
function historyCase(label, versions, host, hasVersion, version, hasCurrent, current, hasLatest, latest) {
    const latestItems = [];
    context = {
        known: versions.map((version, i) => ({ version, i })),
        sources: {
            host,
            current: hasCurrent ? { version: current, i: -1 } : undefined,
            latest: hasLatest ? { changes: { version: latest, items: latestItems }, publishedAt: '' } : undefined,
        },
    };
    const run = fn => fn(hasVersion ? version : undefined).map(entry => {
        if (entry.items === latestItems) return -2;
        assert.equal(typeof entry.i, 'number');
        return entry.i;
    });
    add(label, ['H', vec(versions), +host, +hasVersion, word(version), +hasCurrent, word(current),
        +hasLatest, word(latest)], run(exactHistory), run(actualHistory));
}
function dateCase(publishedAt) {
    context = { known: [], sources: { host: false, latest: { changes: { version: '', items: [] }, publishedAt } } };
    add('date prefix', ['D', word(publishedAt)], actualHistory(undefined)[0].date.length);
}

const points = [9, 10, 11, 12, 13, 32, 0xa0, 0x1680, ...Array.from({length: 11}, (_, i) => 0x2000 + i),
    0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff, 0x85, 0x200b];
for (const code of points) {
    const char = String.fromCodePoint(code);
    for (const english of [false, true]) {
        plainCase('trim U+' + code.toString(16), [0, 1, 2, 3, 1, 9],
            [char + '한😀' + char, char, '', 'inside' + char + 'space', '끝', 'ignored'],
            [char + 'En😀' + char, 'fallback', char, '', 'last', 'ignored'], english);
    }
}
sorting([]);
for (const kind of [-1, 0, 1, 2, 3, 4]) sorting([kind]);
sorting([3, 1, 0, -1, 2, 1, 4, 0, 3]);
sorting([-1, 4]);
plainCase('empty plain text', [], [], [], true, '');
plainCase('date and only unknown kinds', [8], ['숨김'], ['hidden'], false, '1.0.0', '2026-12-06');
const versions = ['', '0.0.0', '1.0.0', '1.2.3', '01.002.0003', '1.2.4', '1.10.0', '2.0.0', 'x',
    '1..3', '1.2.3.4', '1.2.3\n', '1.2.3\r', '1.2.3\u2028', '９.1.1', ' 1.2.3', '+1.0.0',
    '9007199254740992.0.0', '9007199254740993.0.0', '9'.repeat(310) + '.0.0', '8'.repeat(310) + '.0.0'];
for (const a of versions) {
    parseCase(a);
    for (const b of versions) comparison(a, b);
}

for (let mask = 0; mask < 16; mask++) {
    const [host, hasVersion, hasCurrent, hasLatest] = [1, 2, 4, 8].map(bit => Boolean(mask & bit));
    for (const [current, latest] of [['1.2.3', '1.2.3'], ['1.2.3', '1.2.4'], ['1.2.4', '1.2.3'],
        ['1.2.3', '9.9.9'], ['1.2.3', 'x']]) {
        historyCase('history flags and duplicates', ['1.2.4', '1.2.3', 'x', '1.2.3', '1.2.4', '0.0.0'],
            host, hasVersion, '1.2.3', hasCurrent, current, hasLatest, latest);
    }
    historyCase('empty history flags', [], host, hasVersion, '', hasCurrent, '', hasLatest, '');
}
historyCase('known precision boundary in history', ['9007199254740993.0.0', 'junk'],
    true, true, '9007199254740992.0.0', false, '', false, '');
for (const date of ['', '2026-12-06', '2026-12-06T00:00:00Z', '0000-99-99😀', '2026-12-0',
    '2026/12/06', '２０２６-12-06', '2026-١٢-06', '2026-12-0x', ' 2026-12-06']) dateCase(date);

let state = Number(BigInt(seed) & 0xffffffffn);
function number(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const choose = values => values[number(values.length)];
const sample = () => choose(['', '🇰🇷\u0000🙂', '  text  ', '\t', '\u0085', '\u200b', '\u2003소식\uFEFF', 'hello\nthere']);
for (let round = 0; round < Number(rounds); round++) {
    const kinds = Array.from({length: number(32)}, () => number(9) - 2);
    sorting(kinds);
    plainCase('random plain text', kinds, kinds.map(sample), kinds.map(sample), !!number(2), sample(), sample());
    const version = () => number(2) ? choose(versions) :
        Array.from({length: 3}, () => '0'.repeat(number(5)) + number(1000)).join('.');
    const a = version();
    parseCase(a);
    comparison(a, version());
    historyCase('random history', Array.from({length: number(20)}, version), !!number(2), !!number(2), a,
        !!number(2), number(2) ? a : version(), !!number(2), version());
    dateCase(number(2) ? sample() : '2026-12-06' + sample());
}
process.stdout.write(JSON.stringify(cases));
