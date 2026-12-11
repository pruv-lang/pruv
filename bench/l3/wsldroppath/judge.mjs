import { strict as assert } from 'node:assert';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const commit = 'fc7754176';
const source = 'src/renderer/terminal.ts';
const sha256 = '82abfb6c77ce8256b3e2087d7c863fb9ea3d67a401f6a8a68851f0a6306ba8b9';
const terminators = ['\n', '\r', '\u2028', '\u2029'];

function pinnedFunction(copy) {
    const repo = process.env.LAIR_REPO || join(homedir(), 'Projects', 'lair');
    const blob = copy
        ? readFileSync(join(copy, source))
        : execFileSync('git', ['-C', repo, 'show', `${commit}:${source}`]);
    assert.equal(createHash('sha256').update(blob).digest('hex'), sha256,
        `full SHA-256 mismatch for ${source}`);
    const lines = new TextDecoder('utf-8', { fatal: true }).decode(blob).split('\n');
    assert.equal(lines[981], 'function wslPath(path: string): string | undefined {');
    assert.equal(lines[984], '}');
    const declaration = ['function wslPath(path) {', ...lines.slice(982, 985)].join('\n');
    return runInNewContext(`${declaration}\nwslPath`, {}, { filename: `${source}:982–985` });
}

function scalarText(path) {
    for (const c of path) {
        const code = c.codePointAt(0);
        if (code >= 0xd800 && code <= 0xdfff) return false;
    }
    return true;
}

function fixedCases() {
    const paths = [
        '', 'A', 'C:', 'C:relative', 'C:|mixed', 'C:/', 'Z:\\', 'a:/', 'z:\\',
        '0:/x', '9:\\x', '@/a', '@:/a', '[:/a', '`:/a', '{:/a',
        'Ｃ:/fullwidth', 'K:/kelvin', 'é:/x', '😀:/x', '/root', '///root',
        '\\\\host\\share', '//host/share', '\\\\?\\C:\\x', '\\\\.\\C:\\x',
        'C:/Mixed\\Tail//..\\.\\Leaf', 'Q:\\\\Foo\\\\Bar\\', 'Y:///a/b///',
        'A:/file:stream', 'B:/x:C:/z', 'C:/\0a\0b\0', 'D:\\😀\\한글/𝄞',
        'D:/e\u0301/é', 'E:/\t\v\f\x1b\x7f\x85', 'F:/\ufeff\u00a0 ',
        'Z:/\u2027\u202a😀𐀀', 'K:/\ud7ff\ue000\uffff\u{10ffff}', 'c:/t',
    ];
    for (const c of terminators) {
        paths.push(`F:/${c}`, `f:/${c}a`, `F:/a${c}b`, `F:/a${c}`, `F:/a${c}\\`,
            `Q:/${'x/'.repeat(2048)}${c}`, `W:${c}\\x`);
    }
    for (let byte = 0; byte < 128; byte++) paths.push(`M:/x${String.fromCharCode(byte)}y`);
    for (const drive of 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz') {
        paths.push(`${drive}:/X`, `${drive}:\\X`);
    }
    return paths.map(path => ['fixed', path]);
}

function seededCases(seed, count) {
    let state = seed;
    function pick(limit) {
        state ^= state << 13;
        state ^= state >>> 17;
        state ^= state << 5;
        return (state >>> 0) % limit;
    }
    const separators = ['/', '\\'];
    const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
    const badPrefixes = ['', '0:/', 'X', 'X:', 'X::', 'X:~', 'Ω:/', '🚪:\\', '\\\\box\\', '//server/'];
    const tokens = ['a', 'Z', '/', '\\', '//', '/\\', '..', '.', ':', '\0', '\t', '\f',
        '\v', '\x01', '\x7f', '\x85', ' ', '한', '🚀', '\ufeff', 'e\u0301', '\u2027', '\u202a'];
    function scalar() {
        let code = pick(0x110000 - 0x800);
        if (code >= 0xd800) code += 0x800;
        return String.fromCodePoint(code);
    }
    function tail(length, allowTerminators = false) {
        const chunks = [];
        for (let j = 0; j < length; j++) {
            const c = pick(3) === 0 ? scalar() : tokens[pick(tokens.length)];
            chunks.push(!allowTerminators && terminators.includes(c) ? '\t' : c);
        }
        return chunks.join('');
    }
    const cases = [];
    for (let i = 0; i < count; i++) {
        const prefix = `${alphabet[pick(alphabet.length)]}:${separators[pick(2)]}`;
        if (i % 4 === 0) {
            cases.push(['valid', prefix + tail(pick(97))]);
        } else if (i % 4 === 1) {
            let bad = badPrefixes[pick(badPrefixes.length)];
            // A short malformed prefix stays malformed. A separator from a tail cannot complete it.
            if (bad.length < 3) bad += '!x';
            cases.push(['early-invalid', bad + tail(pick(81), true)]);
        } else if (i % 4 === 2) {
            cases.push(['late-invalid', prefix + tail(96 + pick(129)) + terminators[pick(4)]]);
        } else {
            cases.push(['mixed', prefix + terminators[pick(4)] + tail(pick(81), true)]);
        }
    }
    return cases;
}

const [copy, seedText, countText] = process.argv.slice(2);
const wslPath = pinnedFunction(copy);
const seed = Number(seedText);
const count = Number(countText);
assert(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert(Number.isSafeInteger(count) && count >= 0);

const witnesses = fixedCases();
const candidates = [
    ...witnesses,
    ...seededCases(seed, count),
    ['excluded-high-surrogate', 'C:/\ud800'],
    ['excluded-low-surrogate', '\udfffC:/x'],
];
const selected = candidates.filter(([, path]) => scalarText(path));
assert.equal(candidates.length - selected.length, 2);
const byKind = {};
for (const [kind, path] of selected) {
    const output = wslPath(path);
    assert(output === undefined || (typeof output === 'string' && scalarText(output)));
    if (kind === 'valid') assert.notEqual(output, undefined);
    if (kind === 'early-invalid' || kind === 'late-invalid' || kind === 'mixed') {
        assert.equal(output, undefined);
    }
    byKind[kind] = (byKind[kind] ?? 0) + 1;
    const expected = output === undefined ? 'undefined' : `text:${Buffer.from(output, 'utf8').toString('hex')}`;
    process.stdout.write(`${Buffer.from(path, 'utf8').toString('hex')}\t${expected}\n`);
}
console.error(JSON.stringify({ oracle: `${commit}:${source}:982–985`, sha256,
    mode: copy ? 'copy' : 'git', node: process.version, seed, fixed: witnesses.length,
    seeded: count, excludedLoneSurrogates: 2, byKind, judged: selected.length }));
