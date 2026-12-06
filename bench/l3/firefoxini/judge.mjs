import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values: options } = parseArgs({ options: {
    'lair-copy': { type: 'string' },
    seed: { type: 'string', default: '1' },
    random: { type: 'string', default: '3000' },
} });
const sourcePath = 'src/desktop/browser/import/detect.ts';
const source = options['lair-copy']
    ? readFileSync(join(options['lair-copy'], sourcePath), 'utf8')
    : execFileSync('git', ['-C', join(homedir(), 'Projects/lair'), 'show',
        '8bd72631:' + sourcePath], { encoding: 'utf8' });

const pins = [
    "function parseIni(text: string): IniSection[] {",
    "  const sections: IniSection[] = [];",
    "  let current: IniSection | null = null;",
    "  for (const raw of text.split(/\\r?\\n/)) {",
    "    const line = raw.trim();",
    "    if (!line || line.startsWith(';') || line.startsWith('#')) continue;",
    "    if (line.startsWith('[') && line.endsWith(']')) {",
    "      current = { name: line.slice(1, -1), values: new Map() };",
    "      sections.push(current);",
    "      continue;",
    "    }",
    "    const eq = line.indexOf('=');",
    "    if (!current || eq <= 0) continue;",
    "    current.values.set(line.slice(0, eq).trim(), line.slice(eq + 1).trim());",
    "  }",
    "  return sections;",
    "}",
    "  const sections = parseIni(text);",
    "  const entries: { id: string; name: string; dir: string }[] = [];",
    "  for (const s of sections) {",
    "    if (!/^Profile\\d+$/.test(s.name)) continue;",
    "    const path = s.values.get('Path');",
    "    if (!path) continue;",
    "    const relative = s.values.get('IsRelative') !== '0';",
    "    entries.push({ id: path, name: s.values.get('Name') || path, dir: relative ? p.join(root, path) : path });",
    "  }",
    "  // 설치별 기본 프로필을 맨 앞으로",
    "  const defaults = sections.filter((s) => s.name.startsWith('Install')).map((s) => s.values.get('Default')).filter((v): v is string => !!v);",
    "  const rank = (id: string): number => {",
    "    const i = defaults.indexOf(id);",
    "    return i < 0 ? defaults.length : i;",
    "  };",
    "  const ordered = entries.map((e, index) => ({ e, index })).sort((a, b) => rank(a.e.id) - rank(b.e.id) || a.index - b.index).map((x) => x.e);"
];
const sourceLines = source.split(/\r?\n/);
pins.forEach((line, i) => {
    const number = i < 17 ? 85 + i : 106 + i - 17;
    assert.equal(sourceLines[number - 1], line, `Lair line ${number}`);
});

// Strip the pinned TypeScript annotations. The fake join marks relative
// paths by returning an object. Absolute paths stay strings.
const parser = pins.slice(0, 17).join('\n')
    .replace('text: string): IniSection[]', 'text)')
    .replace('sections: IniSection[]', 'sections')
    .replace('current: IniSection | null', 'current');
const detector = pins.slice(17).join('\n')
    .replace('entries: { id: string; name: string; dir: string }[]', 'entries')
    .replace('(v): v is string =>', '(v) =>')
    .replace('(id: string): number =>', '(id) =>');
const oracle = new Function('text', 'p', 'root',
    parser + '\n' + detector + '\nreturn ordered;');

const wire = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const cases = [];
function add(label, text) {
    const ordered = oracle(text, { join: (_root, path) => ({ path }) }, 'root');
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
