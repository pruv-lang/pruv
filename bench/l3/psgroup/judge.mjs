import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [, , copy, casesPath] = process.argv;
const file = 'src/backend/codex-account-watcher.ts';
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const source = fs.readFileSync(path.join(copy, file), 'utf8').split(/\r?\n/);
assert.deepEqual(excerpt.split(/\r?\n/), [
    '// @source src/backend/codex-account-watcher.ts 114-163', ...source.slice(113, 163), '',
]);

const context = vm.createContext({
    PS_OBSERVE_MS: 100,

    setTimeout() {},
    clearTimeout() {},
    spawn(command, args) {
        assert.equal(command, 'ps');
        assert.equal(Array.from(args).join(','), '-eo,pid,pgid');
        const child = new EventEmitter();
        child.pid = context.input.observe;
        child.stdout = new EventEmitter();
        child.stdout.setEncoding = encoding => assert.equal(encoding, 'utf8');
        const { stdout, code } = context.input;
        queueMicrotask(() => {
            child.stdout.emit('data', stdout);
            child.emit('close', code);
        });
        return child;
    },
});
const oracle = vm.runInContext(stripTypeScriptTypes(
    excerpt + '\n;({ members: otherGroupMembersAlive, exit: runDetachedPs });',
), context);

const rows = [];
const expected = [];
const counts = {};
async function members(stdout, owned = 9, self = 1, observe = 2, known) {
    context.input = { stdout, observe, code: 0 };
    context.ownedPgid = owned;
    context.process = { pid: self };
    const raw = ['no', 'yes', 'unknown'].indexOf(await oracle.members());
    assert.ok(raw >= 0);
    const category = known?.id ?? 'members_state';
    if (known) {
        assert.equal(raw, known.raw, JSON.stringify(stdout));
        if (category !== 'KD-3') assert.notEqual(raw, known.port);
    }
    counts[category] = (counts[category] ?? 0) + 1;
    rows.push(['members_state', 's' + Buffer.from(stdout).toString('hex'), owned, self, observe]);
    expected.push(known?.port ?? raw);
}

for (const table of [
    '', ' ', '\t\r\n', 'x', '12', 'one\n2', 'one\n7 9', '1 2', '7 9',
    'PID PGID\n7 9', '  PiDx invalid\r\n7 9', 'pidX invalid', 'pidx',
    '1 9', '2 9', '1 9\n2 9', 'x 9\n7 9', '7 9\nx 9', '7 x\n8 9',
    '\r\v7\f9\textra columns\r', '7\r9', '7\n9', '7 9\ngarbage',
    '7 9 \0', '7 \0', '+7 +000000000000009', '000000000000007 9',
    '7 +', '- 9', '7 -0', '7 +0',
]) await members(table);
for (const [table, owned] of [
    ['999999999999999 -999999999999999', -999999999999999],
    ['-999999999999999 999999999999999', 999999999999999],
    ['7 -0', 0], ['-0 1', 1], ['7 -99', -99], ['1 2', 2],
]) await members(table, owned, 11, 12);

for (const token of ['1e3', '0x10', '0b1', '0o7', '.5', '5.', '1.5', '+.5', '1000000000000000', '0000000000000000']) {
    assert.equal(Number.isFinite(Number(token)), true, token);
    const known = { id: 'KD-1', raw: 1, port: 2 };
    await members(token + ' 9', 9, 20, 21, known);
    const pgid = Number(token);
    await members('7 ' + token, Math.trunc(pgid), 20, 21, {
        ...known, raw: Number(Number.isInteger(pgid)),
    });
}
for (const token of ['12abc', '1_0', '--1', 'Infinity']) {
    assert.equal(Number.isFinite(Number(token)), false, token);
    await members(token + ' 9');
    await members('7 ' + token);
}
// Number('') is finite, but the line loop never parses an empty field.
assert.equal(Number(''), 0);
await members('7 \t');
await members('\t ');

for (const space of ['\u00a0', '\u1680', '\u2003', '\u2028', '\u2029', '\u202f', '\ufeff', '\u3000']) {
    assert.match(space, /^\s$/u);
    await members('7' + space + '9', 9, 1, 2, { id: 'KD-2', raw: 1, port: 0 });
    await members(space + '7 9' + space, 9, 1, 2, { id: 'KD-2', raw: 1, port: 2 });
}

// Invalid UTF-8 is outside the entry domain. Exercise the host-decoded input.
const badBytes = Buffer.from([0xff, 32, 57]);
const decoded = badBytes.toString('utf8');
assert.equal(decoded, '\ufffd 9');
assert.notDeepEqual(Buffer.from(decoded), badBytes);
await members(decoded, 9, 1, 2, { id: 'KD-3', raw: 2, port: 2 });

let seed = 0x15d7f777;
function rand(max) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return (seed >>> 8) % max;
}
const pick = values => values[rand(values.length)];
for (let i = 0; i < 15000; i++) {
    const owned = pick([0, 1, -1, 9, -99, 10000]);
    const self = 100 + rand(500);
    const observe = self + 1;
    const n = 3 + rand(20);
    const lines = Array.from({ length: n }, (_, j) => {
        const other = 1000 + i * 23 + j;
        const sep = pick([' ', '  ', '\t', '\r', '\v', '\f']);
        const normal = other + sep + (owned + 1 + rand(10));
        return pick([normal, ' ' + normal + ' extra\r', '\t' + normal,
            String(other), ' \t\r', 'PiDx foo bar']);
    });
    const slot = pick([0, n >> 1, n - 1, -1]);
    if (slot >= 0) lines[slot] = pick([self, self, observe, 99, 99, 99]) + '\t' + owned;
    if (rand(5) === 0) lines.unshift('x ' + owned);
    if (rand(5) === 0) lines.push('99 nope');
    lines.unshift(pick(['PID PGID', '  PID  PGID', '']));
    await members(lines.join('\n') + pick(['', '\n']), owned, self, observe);
}

await members('PID PGID\n' + '1234567 1234567\n'.repeat(199999) + '7654321 9\n');
await members(' '.repeat(16777216 - 3) + '7 9');

for (const hasPid of [false, true]) {
    for (const code of [0, 1, 255, -1, null, -9223372036854775808n, 9223372036854775807n]) {
        context.input = { stdout: '', observe: hasPid ? 42 : undefined, code };
        // JS receives a numeric nonzero exit code. The harness retains full i64 boundaries.
        if (typeof code === 'bigint') context.input.code = Number(code);
        const raw = await oracle.exit().then(() => 0, () => 2);
        counts.ps_exit_state = (counts.ps_exit_state ?? 0) + 1;
        rows.push(['ps_exit_state', Number(hasPid), code ?? -1]);
        expected.push(raw);
    }
}

fs.writeFileSync(casesPath, rows.map(row => row.join(' ')).join('\n') + '\n');
process.stdout.write(JSON.stringify(counts) + '\n' + expected.join('\n') + '\n');
