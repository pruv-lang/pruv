import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [oracleFile, seed, randomCount] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(oracleFile, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const hex = s => 'x' + Buffer.from(s).toString('hex');
const max = oracle.MAX_SENTENCE;

function row(kind, fields, expected) {
    console.log(JSON.stringify([kind, fields.join(' '), expected]));
}

const voice = (voiceURI, name, lang, isDefault = false) =>
    ({ voiceURI, name, lang, default: isDefault });

function pick(voices, setting, sentence) {
    const selected = oracle.pick(voices, setting, sentence);
    row('pick', ['pick', hex(setting), hex(sentence),
        ...voices.flatMap(v => [hex(v.voiceURI), hex(v.name), hex(v.lang), Number(v.default)])],
        selected === -1 ? '-' : String(selected));
}

function splitSpec(input) {
    const parts = [];
    const differences = new Set();
    const trim = text => {
        const trimmed = text.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+(?![\s\S])/g, '');
        if (trimmed !== text.trim()) differences.add('KD2');
        return trimmed;
    };
    let rest = input;
    while (rest.length > max) {
        const head = rest.slice(0, max);
        const comma = Math.max(...[',', '，', '、', ';'].map(sep => head.lastIndexOf(sep)));
        const space = head.lastIndexOf(' ');
        let end = comma > 0 ? comma + 1 : space > 0 ? space + 1 : max;
        if (rest.charCodeAt(end - 1) >= 0xd800 && rest.charCodeAt(end - 1) <= 0xdbff) {
            differences.add('KD1');
            end = end === 1 ? 2 : end - 1;
        }
        parts.push(trim(rest.slice(0, end)));
        rest = trim(rest.slice(end));
    }
    if (rest) parts.push(rest);
    return [parts, [...differences]];
}

function split(text) {
    const expected = oracle.splitLong(text);
    const [spec, differences] = splitSpec(text);
    const same = JSON.stringify(expected) === JSON.stringify(spec);
    if (!same && differences.length === 0) throw new Error('Unexpected split specification difference');
    const kind = same ? 'split' : 'split-' + differences.sort().join('-');
    row(kind, ['split', max, hex(text)], (same ? expected : spec).map(hex).join(','));
}

function keep(text) {
    row('keep', ['keep', hex(text)], String(oracle.keep(text)));
}

const voices = [
    voice('effects', 'Albert', 'EN_us'),
    voice('english', 'Natural', 'en-US'),
    voice('korean', 'Natural', 'ko_KR'),
    voice('system', 'Bubbles', 'fr', true),
];
for (const sentence of ['한', 'ㄱ', 'ㆎ', '힣', '123', 'abc', 'abc 한', '', 'é', '😀']) {
    pick(voices, 'auto', sentence);
    pick(voices, 'missing', sentence);
}
pick(voices, 'effects', '한글');
pick([], 'auto', 'abc');
pick(voices.slice(0, 1), 'auto', '한');
pick(voices.slice(0, 2), 'auto', '7');
pick([voices[0], voice('default', 'Bubbles', 'en', true), voices[1]], 'auto', 'A');
pick([voices[0], voices[1], voice('english', 'Duplicate', 'ko', true)], 'english', '한');
pick([voice('auto', 'Albert', 'e'), voices[1]], 'auto', 'A');
pick([voice('ko', 'Kathy', 'ko'), voices[1]], 'auto', 'abc 한');

for (const text of [
    '', 'x', ' x ', ' '.repeat(201), 'x'.repeat(200), 'x'.repeat(201),
    ',' + 'x'.repeat(200), 'x'.repeat(199) + ',xy', 'x'.repeat(200) + ',xy',
    'x'.repeat(100) + ' space' + 'x'.repeat(110),
    'x'.repeat(100) + '，' + 'a'.repeat(50) + ' ' + 'b'.repeat(80),
    'a'.repeat(90) + '、' + 'x'.repeat(130), 'a'.repeat(75) + ';' + 'x'.repeat(150),
    '가'.repeat(201), '한'.repeat(199) + '🙂a', 'a'.repeat(198) + '🙂bc',
    'a'.repeat(200) + '🙂bc', 'a'.repeat(200) + '\t \r\n',
    'a'.repeat(200) + '\u00a0\ufeffz', 'a'.repeat(200) + '\u3000z',
    'a한'.repeat(262144),
]) split(text);

for (const ch of [
    '', ' ', '\t\n', '0', '9', 'A', 'Z', 'a', 'z', '[', '\0', '×', '÷',
    'ㄱ', 'ㆎ', '가', '힣', 'À', 'ÿ', '一', '鿿', '０', '９', 'Ａ', 'Ｚ', 'ａ', 'ｚ',
    '、', '😀', '\u00a0', '\u3000',
]) {
    keep(ch);
    keep(' ! ' + ch + ' 🙂 ');
}

let state = Number(seed) >>> 0;
function rand(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state * n / 4294967296);
}
const tags = ['ko_KR', 'KO', 'ko__kr', 'EN_us', 'en-US', 'EN', 'fr', 'e', '', '_ko'];
const names = ['Albert', 'Bad News', 'Kathy', 'Wobble', 'Zarvox', 'Natural', 'Fred!', '한글'];
const splitChars = [...'xAb한ㄱ,，、; 🙂\t\n'];
const keepChars = [...' !09Azㄱㆎ가힣Àÿ×÷一鿿９Ｚａ、🙂'];
const generate = (alphabet, length) =>
    Array.from({ length }, () => alphabet[rand(alphabet.length)]).join('');
for (let i = 0; i < Number(randomCount); i++) {
    const list = Array.from({ length: rand(12) }, (_, index) =>
        voice(String(index), names[rand(names.length)], tags[rand(tags.length)], rand(5) === 0));
    const settings = ['auto', 'missing', String(rand(12))];
    const sentences = ['한', 'abc', 'abc 한', '123!', '😀', ''];
    pick(list, settings[rand(settings.length)], sentences[rand(sentences.length)]);
    split(generate(splitChars, rand(650)));
    keep(generate(keepChars, rand(8)));
}
