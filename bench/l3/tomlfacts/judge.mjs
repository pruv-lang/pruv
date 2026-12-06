import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const FILE = 'src/backend/migrate/work-checkup-extras.ts';
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const pinned = fs.readFileSync(path.join(copy, FILE), 'utf8').replaceAll('\r\n', '\n').split('\n');
// Every section of lair-lines.ts must be the pinned file's lines, byte for byte.
const parts = excerpt.split(/^\/\/ @source (\S+) (\d+)-(\d+)\n/m);
assert.equal(parts[0], '');
assert.ok(parts.length > 1 && (parts.length - 1) % 4 === 0);
for (let i = 1; i < parts.length; i += 4) {
    assert.equal(parts[i], FILE);
    assert.equal(parts[i + 3], pinned.slice(Number(parts[i + 1]) - 1, Number(parts[i + 2])).join('\n') + '\n', `lines ${parts[i + 1]}-${parts[i + 2]}`);
}

const names = '({ codexExtFacts, packNames, packHooks, verdictOf })';
function load(source, extra = {}) {
    const sandbox = vm.createContext(extra);
    vm.runInContext(stripTypeScriptTypes(source.replace(/^\/\/ @source .*\n/gm, '').replaceAll('export function', 'function')), sandbox);
    return vm.runInContext(names, sandbox);
}
// exact: the Lair lines as they are. spec: the same lines with `\s` as the ASCII set and sort() by UTF-8 bytes
// (KD-1: `\s` is the Unicode set; KD-3: sort() orders UTF-16 units). The spec result is what the ports must give;
// every case where exact and spec differ is counted on stderr.
const exact = load(excerpt);
const spec = load(excerpt.replaceAll('\\s', '[ \\t-\\r]').replaceAll('.sort()', '.sort(byteOrder)'),
    { byteOrder: (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)) });

const hex = text => Buffer.from(text).toString('hex');
const scan = scanned => scanned === undefined ? '-' : `${scanned.count}:${scanned.more ? 1 : 0}:${scanned.names.length ? scanned.names.map(hex).join(',') : '-'}`;
const VERDICTS = { used: 0, only: 1, off: 2, unknown: 3, unread: 4 };

function run(pieces, [entry, ...args]) {
    switch (entry) {
        case 'toml_facts': {
            const f = pieces.codexExtFacts(args[0]);
            return String((f.skillsConfig ? 1 : 0) + (f.agentsOff ? 2 : 0) + (f.hooksOff ? 4 : 0) + 8 * f.hooks.count);
        }
        case 'toml_hooks_events': {
            const events = pieces.codexExtFacts(args[0]).hooks.events;
            return events.length ? events.join(',') : '-';
        }
        case 'pack_names': return scan(pieces.packNames(args[0]));
        case 'pack_hooks': return scan(pieces.packHooks({ count: args[0], events: args[1] }));
        case 'pack_verdict': {
            const engines = [];
            ['reads', 'off', 'unknown', 'unread'].forEach((state, k) => { for (let i = 0; i < args[k]; i++) engines.push({ state }); });
            return String(VERDICTS[pieces.verdictOf(engines)]);
        }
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
