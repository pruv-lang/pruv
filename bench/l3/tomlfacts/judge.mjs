import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const FILE = 'src/backend/migrate/work-checkup-extras.ts';
const pinned = fs.readFileSync(path.join(copy, FILE), 'utf8').replaceAll('\r\n', '\n').split('\n');
// The judged line ranges of the pinned file, each with the declaration its first line must hold.
const RANGES = [
    [20, 21, 'const COUNT_LIMIT'], [35, 43, 'interface CodexExtFacts'], [45, 84, 'type TomlMulti'],
    [86, 107, 'interface TomlHookGroup'], [109, 167, ''], [193, 199, 'interface Scan'],
    [283, 287, 'function packNames'], [304, 307, 'function packHooks'], [311, 317, 'function verdictOf'],
];
const excerpt = RANGES.map(([from, to, head]) => {
    assert.ok(pinned[from - 1].includes(head), `line ${from} is not ${head}`);
    assert.ok(to <= pinned.length);
    return pinned.slice(from - 1, to).join('\n') + '\n';
}).join('\n');
assert.ok(pinned[109].includes('function codexExtFacts'));

const names = '({ codexExtFacts, packNames, packHooks, verdictOf })';
function load(source, extra = {}) {
    const sandbox = vm.createContext(extra);
    vm.runInContext(stripTypeScriptTypes(source.replaceAll('export interface', 'interface').replaceAll('export function', 'function')), sandbox);
    return vm.runInContext(names, sandbox);
}
// exact: the Lair lines as they are. spec: the same lines with `\s` as the ASCII set and sort() by UTF-8 bytes
// (KD-1: `\s` is the Unicode set; KD-3: sort() orders UTF-16 units). The spec result is what the ports must give;
// every case where exact and spec differ is counted on stderr.
const exact = load(excerpt);
const spec = load(excerpt.replaceAll('\\s', '[ \\t-\\r]').replaceAll('.sort()', '.sort(byteOrder)'),
    { byteOrder: (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)) });

const hex = text => Buffer.from(text).toString('hex');
const list = names => names.length ? names.join(',') : '-';
const pack = packed => packed === undefined ? '-' : `${packed.count}:${packed.more ? 1 : 0}:${list(packed.names.map(hex))}`;
const bit = flag => flag ? 1 : 0;

function run(pieces, [entry, ...args]) {
    switch (entry) {
        case 'codex_ext_facts': {
            const f = pieces.codexExtFacts(args[0]);
            return `${bit(f.skillsConfig)}${bit(f.agentsOff)}${bit(f.hooksOff)} ${f.hooks.count} ${list([...f.hooks.events])}`;
        }
        case 'codex_ext_count': return String(pieces.codexExtFacts(args[0]).hooks.count);
        case 'pack_names': return pack(pieces.packNames(args[0]));
        case 'pack_hooks': return pack(pieces.packHooks({ count: args[0], events: args[1] }));
        case 'verdict_of': return pieces.verdictOf(args[0].map(state => ({ state })));
        default: assert.fail('Unknown entry ' + entry);
    }
}

const cases = JSON.parse(fs.readFileSync(casesFile, 'utf8'));
const out = [];
const kd = {};
for (const row of cases) {
    const want = run(spec, row);
    const got = run(exact, row);
    if (want !== got) kd[row[0]] = (kd[row[0]] ?? 0) + 1;
    out.push(want);
}
fs.writeSync(1, out.join('\n') + '\n');
const entries = Object.entries(kd).map(([key, n]) => `${key} ${n}`).join(', ');
console.error(`KD-explained (exact Lair differs from the ASCII-set / byte-order spec): ${entries || 'none'}`);
