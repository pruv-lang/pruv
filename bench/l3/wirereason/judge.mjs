import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
assert(copy, 'usage: node judge.mjs <lair-copy> [seed] [random]');
const count = Number(random);
assert(Number.isSafeInteger(count) && count >= 0);
assert(Number.isSafeInteger(Number(seed)));

function pinned(path, sha256) {
    const bytes = readFileSync(join(copy, path));
    assert.equal(createHash('sha256').update(bytes).digest('hex'), sha256, path);
    return bytes.toString('utf8');
}

const reasonSource = pinned('src/backend/wire-reason.ts',
    '6ab73336a7862c95c20b536654163eac847da642b3a07a9987036fc96f92d594');
const wireSource = pinned('src/shared/i18n/wire.ts',
    '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad');

function extract(declaration, closing) {
    const start = wireSource.indexOf(declaration);
    const end = wireSource.indexOf('\n' + closing, start);
    assert(start >= 0 && end > start, declaration);
    return wireSource.slice(start, end + 1 + closing.length).replace(/^export /, '');
}

const shared = [
    extract('export function isWireText(', '}'),
    extract('export const LEGACY_ARGS:', '};'),
    extract('function argsOf(', '}'),
    extract('function render(', '}'),
    extract('export function wireLocal(', '}'),
    extract('export function wireOf(', '}'),
].join('\n');

const timeoutKey = 'wireWork.git.reason.timeout';
const emptyKey = 'wireWork.git.reason.empty';
const legacyKey = 'wireRemote.blocked.restart';
const ko = {
    [timeoutKey]: '시간이 너무 오래 걸려 멈췄습니다.',
    [emptyKey]: 'Git 이 이유를 알리지 않았습니다.',
    [legacyKey]: '재시작 대기: {listKo}',
    plain: '한국어 {item}',
    missing: '누락 {absent}',
    koOnly: '한국어만 {item}',
    blank: '',
};
const en = {
    [timeoutKey]: 'Stopped because it took too long.',
    [emptyKey]: "Git didn't give a reason.",
    [legacyKey]: 'Restart blocked: {listEn}',
    plain: 'English {item}',
    missing: 'Missing {absent}',
    blank: '',
};
const has = (key) => Object.hasOwn(ko, key);
const wire = (key, args) => ({ key, args });
// Same implementation as backend/requests/common.ts at the host boundary.
const message = (error) => error instanceof Error ? error.message : String(error);
const firstLine = (text) => text;
const { wireOf, wireReason, heldNoticeI18n, gitReasonEn, heldNotice } = new Function(
    'ko', 'en', 't', 'wire', 'message', 'firstLine',
    stripTypeScriptTypes(shared + '\n' + reasonSource.replace(/^import .*$/gm, '')
        .replace(/^export /gm, '')) +
        '\nreturn { wireOf, wireReason, heldNoticeI18n, gitReasonEn, heldNotice };',
)(ko, en, { has }, wire, message, firstLine);

const cases = [];
let kd1 = 0;
const hex = (s) => Buffer.from(s, 'utf8').toString('hex') || '-';
const result = (s) => 'S' + hex(s);
const bit = (value) => Number(Boolean(value));
const list = (items) => [items.length, ...items.map(hex)];
function add(input, expected) {
    cases.push({ input: input.join(' '), expected });
}

function git(err, out = '', timedOut = false) {
    let expected = gitReasonEn({ err, out, timedOut });
    if (/[\uD800-\uDBFF]$/.test(expected)) {
        kd1++;
        expected = expected.slice(0, -1);
    }
    add(['git', hex(err), hex(out), bit(timedOut), hex(en[timeoutKey]), hex(en[emptyKey])],
        result(expected));
}

function fields(i18n) {
    const valid = i18n !== undefined;
    const key = valid ? i18n.key : '';
    const templateKo = ko[key];
    const templateEn = Object.hasOwn(en, key) ? en[key] : templateKo;
    const known = has(key) && typeof templateKo === 'string' && typeof templateEn === 'string';
    const entries = Object.entries(i18n?.args ?? {});
    return [bit(valid), bit(known), hex(key), hex(known ? templateKo : ''),
        hex(known ? templateEn : ''), ...list(entries.map(([name]) => name)),
        ...list(entries.map(([, value]) => String(value)))];
}

function reason(error) {
    const i18n = wireOf(error);
    const drawn = wireReason(error);
    add(['reason', bit(i18n !== undefined), ...fields(i18n), hex(message(error))],
        [result(drawn.reason), result(drawn.reasonEn)].join(' '));
}

const errorWith = (fallback, i18n) => Object.assign(new Error(fallback), { i18n });
function held(fallback, raw) {
    const { bodyI18n } = heldNoticeI18n(fallback, raw);
    const i18n = wireOf(errorWith(fallback, raw));
    add(['held', bit(raw), ...fields(i18n), hex(fallback)],
        [bit(bodyI18n), result(bodyI18n?.args.reason ?? ''),
            result(bodyI18n?.args.reasonEn ?? '')].join(' '));
}

function body(fallback) {
    add(['body', hex(fallback)], result(heldNotice('queue-id', fallback, undefined).body));
}

const whitespace = [...'\t\n\v\f\r \u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF'];
git('', '', true);
git('ignore me', 'also ignored', true);
git('');
git('', 'from stdout');
git('\t \u3000', 'stdout must be ignored');
for (const text of ['one', 'one\ntwo', 'one\ntwo\nthree', 'one\ntwo\nthree\nfour',
    'first\n\nthird\nfourth', 'first\r\n\r\nthird\r\nfourth', 'a\rb', 'a\r\nb',
    '  \u180Ex\u200By\u0085  ']) git(text);
for (const space of whitespace) {
    git(space + 'a' + space + space + 'b' + space);
    git(space, 'ignored');
}
for (const units of [299, 300, 301]) {
    for (const ch of ['a', 'é', '한', '😀']) {
        git(ch.repeat(Math.floor(units / ch.length)) + 'a'.repeat(units % ch.length));
    }
}
git('a'.repeat(299) + '😀tail');
git('한'.repeat(299) + '\u3000\t\u00A0tail');
git('a'.repeat(300) + ' \u2000tail');
git('a\n'.repeat(32768) + 'last line');

const wires = [
    undefined, { key: '', args: {} }, { key: 'a'.repeat(201) },
    { key: '😀'.repeat(100) }, { key: '😀'.repeat(100) + 'a' },
    { key: 'plain', args: [] }, { key: 'plain', args: { item: false } },
    { key: 'plain', args: { item: Infinity } }, { key: 'plain', args: { item: 0 } },
    { key: 'plain' }, { key: 'plain', args: { item: '값\n😀' } },
    { key: 'unknown' }, { key: 'missing' }, { key: 'blank' },
    { key: 'koOnly', args: { item: 'fallback template' } },
    { key: legacyKey, args: { list: 'old' } },
    { key: legacyKey, args: { list: 'old', listEn: 'new', listKo: '' } },
];
for (const i18n of wires) {
    reason(errorWith('원문\nfallback', i18n));
    held('원문\nfallback', i18n);
}
reason('plain string');
reason(null);
body('');
body('줄\n😀');

let state = Number(seed) >>> 0;
function rand(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 0x100000000 * n);
}
const pick = (items) => items[rand(items.length)];
const alphabet = ['a', 'é', '한', '😀', '\u180E', '\u200B', '\u0085', ...whitespace];
function randomText(limit) {
    return Array.from({ length: rand(limit + 1) }, () => pick(alphabet)).join('');
}
for (let i = 0; i < count; i++) {
    switch (rand(6)) {
        case 0: case 1:
            git(randomText(650), randomText(50), rand(10) === 0);
            break;
        case 2:
            git(Array.from({ length: rand(7) }, () =>
                pick(['é', '한', '😀', 'x']).repeat(rand(320))).join(pick(['\n', '\r\n'])));
            break;
        case 3:
            reason(errorWith(randomText(40), pick(wires)));
            break;
        case 4:
            held(randomText(40), pick(wires));
            break;
        case 5:
            body(randomText(40));
            break;
    }
}
console.error('KD-1: ' + kd1);
console.log(JSON.stringify(cases));
