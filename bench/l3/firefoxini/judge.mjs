// LMAP-ACL judge: runs the Lair lines run.py cut into <dir>/lair.ts (by number and sha256) and prints the cases.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const { values: options } = parseArgs({ options: {
    lair: { type: 'string' },
    seed: { type: 'string', default: '1' },
    random: { type: 'string', default: '3000' },
} });
const { detect } = await import(pathToFileURL(join(options.lair, 'lair.ts')).href);

// The fake join marks relative paths by returning an object. Absolute paths stay strings.
const wire = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const cases = [];
function add(label, text) {
    const ordered = detect(text, { join: (_root, path) => ({ path }) }, 'root');
    const expected = ordered.map(({ id, name, dir }) =>
        [wire(id), wire(name), typeof dir === 'string' ? 0 : 1].join(':')).join(',');
    cases.push({ label, input: wire(text), expected });
}
add('empty', '');
add('before header', 'Path=before\nName=before\nDefault=before\n[Profile1]\n=ignored\nPath=after');
add('CRLF', '[Profile1]\r\nPath=한😀\r\nName=naïve\r\nIsRelative=0\r\n');
add('lone CR', '[Profile1]\nPath=a\rName=b\r');
add('lone brackets', '[Profile0]\n[\nPath=x\n]\nName=y\n[]\nPath=ignored');
add('non-profile headers', '[Profile]\nPath=a\n[Profile0x]\nPath=b\n[ Profile0]\nPath=c\n[Profile２]\nPath=d\n[Profile0\r]\nPath=e');
add('zero padded profiles', '[Profile000]\nPath=a\n[Profile9]\nPath=b');
add('flag variants', ['0', '00', ' 0 ', '', '٠'].map((v, i) =>
    `[Profile${i}]\nPath=${i}\nIsRelative=${v}`).join('\n'));
add('duplicate keys', '[Profile0]\nPath=old\nPath=new=ok\nName=x\nName=\nIsRelative=0\nIsRelative=1\n#Path=no\n;Name=no');
add('empty paths', '[Profile0]\nPath=old\nPath=   \n[Profile1]\nName=orphan\n[Profile2]\nPath=');
add('ranking', '[Profile0]\nPath=a\nName=first\n[Profile0]\nPath=b\n[Profile0]\nPath=c\n[Profile1]\nPath=b\nName=second\n[Install]\nDefault=c\n[Installer]\nDefault=b\n[Installer]\nDefault=c\n[Install3]\nDefault=missing\n[install]\nDefault=a');
add('empty and overwritten defaults', '[Profile1]\nPath=a\n[Profile2]\nPath=b\n[InstallA]\nDefault=a\nDefault=\n[InstallB]\nDefault=a\nDefault=b');
add('preserve internal code points', '[Profile0]\nPath=中 😀\u200b\u0085\u0000x\nName=\u180e한\u200b');
const spaces = [9, 10, 11, 12, 13, 32, 0xa0, 0x1680,
    ...Array.from({ length: 11 }, (_, i) => 0x2000 + i),
    0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff];
for (const cp of spaces) {
    const w = String.fromCodePoint(cp);
    add(`whitespace U+${cp.toString(16)}`,
        `${w}[Profile0]${w}\n${w}Path${w}=${w}あ😀${w}\n${w}Name${w}=${w}é${w}\n${w}[Install]${w}\n${w}Default${w}=${w}あ😀${w}`);
}

const fixedBefore = cases.length;
add('same rank keeps file order', '[Profile1]\nPath=z\n[Profile0]\nPath=y\n[Install1]\nDefault=missing');
add('default matches third only', '[Profile0]\nPath=a\n[Profile1]\nPath=b\n[Profile2]\nPath=c\n[Install1]\nDefault=c');
add('install without default', '[Profile0]\nPath=a\n[Install1]\nLocked=1\n[Profile1]\nPath=b');
add('absolute with name', '[Profile0]\nName=n\nPath=/abs/p\nIsRelative=0');
add('path then empty path', '[Profile0]\nPath=a\nPath=\n[Profile1]\nPath=b');
{
    const lines = [];
    for (let i = 0; i < 200; i++) lines.push(`[Profile${i}]\nPath=Profiles/${i}.한\nName=Profile ${i}\nIsRelative=1`);
    for (let i = 0; i < 5; i++) lines.push(`[Install${i}]\nDefault=Profiles/${199 - i}.한`);
    add('200 profiles 5 installs', lines.join('\n') + '\n');
}
assert.equal(cases.length - fixedBefore, 6);

let state = Number(options.seed) >>> 0;
function next(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const pick = values => values[next(values.length)];
const pad = () => next(3) === 0 ? String.fromCodePoint(pick(spaces)) : '';
const values = ['', 'a', 'b', '😀', 'é', 'e\u0301', '中', 'x=y', '0', '00', '\r', '#', ']', '[', '\u00a0'];
const keys = ['Path', 'Path', 'Name', 'IsRelative', 'Default', '', 'PATH', 'unknown'];
const headers = ['Profile0', 'Profile001', 'Profile2', 'Profile２', 'Profile0x', '', ' Profile0', 'Install', 'InstallFoo', 'Install🙂', 'install'];
const randomCount = Number(options.random);
assert(Number.isSafeInteger(randomCount) && randomCount >= 0);
for (let i = 0; i < randomCount; i++) {
    const lines = [];
    const blocks = next(13);
    for (let j = 0; j < blocks; j++) {
        if (next(5) !== 0) lines.push(pad() + '[' + pick(headers) + ']' + pad());
        if (next(2) === 0) lines.push('Path=' + pick(values), 'Default=' + pick(values));
        const fields = next(9);
        for (let k = 0; k < fields; k++) {
            lines.push(pad() + (next(6) === 0 ? pick([';', '#', '[', ']']) + pad() : '')
                + pick(keys) + pad() + '=' + pad() + pick(values) + pad());
        }
    }
    if (next(2) === 0) lines.push('');
    add(`random-${i}`, lines.join(pick(['\n', '\r\n'])));
}
console.log(JSON.stringify(cases));
