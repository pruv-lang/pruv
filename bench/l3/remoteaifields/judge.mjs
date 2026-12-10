import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
// The judged lines are cut from the Lair source by number; run.py asserts their sha256 first.
const file = 'src/desktop/remote-ai-actions.ts';
const lines = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
const range = (start, end) => lines.slice(start - 1, end).join('\n');

const ts = [
    range(18, 26), range(51, 55), range(58, 60), range(80, 90),
    range(99, 102), range(105, 109), range(116, 127),
    'return { NAME_CHARS, OS_CHARS, VERSION_CHARS, DETAIL_CHARS, CHECK_ROWS,'
        + ' listenFields, revocable, deviceIdOf, nameOf, tailscaleServeFields, liveDevice, settle };',
].join('\n');
class WireError extends Error {}
const evaluate = (params, body) =>
    new Function('return ' + stripTypeScriptTypes(`(function (${params}) {\n${body}\n})`))();
const oracle = evaluate('WireError, wire', ts)(WireError, x => x);
const idLimit = Number(lines[80].match(/value\.length > (\d+)/)[1]);

const cases = [];
const flag = x => Number(x);
const hex = x => Buffer.from(x, 'utf8').toString('hex') || '-';
const list = x => x.join(',') || '-';
const add = (op, args, expected) => cases.push({
    input: [op, ...args].join(' '), expected: String(expected),
});
// The wire stub returns the message key, so a WireError's message names which check failed.
const errors = {
    'wireRemote.app.remoteDeviceIdInvalid': 'DeviceIdInvalid',
    'wireRemote.app.remoteNameInvalid': 'NameInvalid',
    'wireRemote.app.remoteDeviceGone': 'DeviceGone',
};
const verdict = (fn, ok) => {
    try {
        return ok(fn());
    } catch (error) {
        if (!(error instanceof WireError)) throw error;
        assert.ok(errors[error.message], error.message);
        return errors[error.message];
    }
};
function texts(value) {
    const isText = typeof value === 'string';
    const args = [flag(isText), hex(isText ? value : '')];
    add('device_id_of', args, verdict(() => oracle.deviceIdOf(value), () => 'ok'));
    add('name_of', args, verdict(() => oracle.nameOf(value, 'name'), name => 'ok:' + hex(name)));
}
function revocableCase(revoked, states) {
    const result = oracle.revocable({
        devices: revoked.map(x => ({ revokedAt: x ? 'date' : null })),
        invites: states?.map(state => ({ state })),
    });
    add('revocable', [list(revoked), list(states ?? [])], `${result.devices} ${result.invites}`);
}
// A closed invite flag stands for each non-open InviteState in turn.
const closed = ['used', 'expired', 'revoked'];
function counts(revoked, open) {
    revocableCase(revoked, open?.map((x, i) => x ? 'open' : closed[i % 3]));
}
// TailscaleServePhase, src/remote/shared.ts 979, read from the source.
const union = n => [...readFileSync(join(copy, 'src/remote/shared.ts'), 'utf8').split(/\r?\n/)[n - 1]
    .split('=')[1].matchAll(/'([^']*)'/g)].map(m => m[1]);
const servePhases = union(979);
const inviteStates = union(328);
assert.equal(servePhases.length, 10);
assert.equal(inviteStates.length, 4);
let outsideUnion = 0;
function human(phase, approval, off) {
    // KD-3: text outside the closed union cannot be a ServePhase.
    if (!servePhases.includes(phase)) { outsideUnion++; return; }
    const result = oracle.tailscaleServeFields({ phase }, approval, off);
    add('needs_human', [phase, flag(approval), flag(off)], flag(result.needsHuman));
}
async function settle(failed, before, after) {
    const failure = new Error('run failed');
    let reflected = before;
    const host = { handle: async () => { reflected = after; } };
    let result;
    try {
        const fields = await oracle.settle(host, async () => { if (failed) throw failure; },
            () => reflected, () => ({}));
        result = fields.partial ? 'Partial' : 'Fields';
    } catch (error) {
        assert.equal(error, failure);
        result = 'Rethrow';
    }
    add('settle', [flag(failed), flag(before), flag(after)], result);
}

for (const [op, expected] of Object.entries({
    name_chars: oracle.NAME_CHARS, os_chars: oracle.OS_CHARS, version_chars: oracle.VERSION_CHARS,
    detail_chars: oracle.DETAIL_CHARS, check_rows: oracle.CHECK_ROWS, device_id_max: idLimit,
})) add(op, [], expected);

const bools = [false, true];
function listen(door, tsEnabled, tsListening, cfEnabled, cfListening) {
    // `listening[t] !== null` is the port's `listening` flag; the message may be empty.
    const result = oracle.listenFields({
        state: door ? 'on' : 'off',
        settings: { tailscale: { enabled: tsEnabled }, cloudflare: { enabled: cfEnabled } },
        listening: { tailscale: tsListening ? '' : null, cloudflare: cfListening ? 'message' : null },
    });
    const expected = result.listen === undefined ? 'none' : result.listen === 'ok' ? 'ok'
        : `failed:${flag(result.listenFailed.includes('tailscale'))}${flag(result.listenFailed.includes('cloudflare'))}`;
    add('listen_state', [door, tsEnabled, tsListening, cfEnabled, cfListening].map(flag), expected);
}
for (const a of bools) for (const b of bools) for (const c of bools) {
    for (const d of bools) for (const e of bools) listen(a, b, !c, d, !e);
}
function live(found, revoked) {
    const devices = found ? [{ deviceId: 'id', revokedAt: revoked ? 'date' : null }] : [];
    add('live_device', [flag(found), flag(revoked)], verdict(() => oracle.liveDevice({ devices }, 'id'), () => 'ok'));
}
for (const found of bools) for (const revoked of bools) live(found, revoked);
for (const failed of bools) for (const before of bools) for (const after of bools) await settle(failed, before, after);

const phases = ['needs-approval', 'needs-login', 'needs-machine-auth', 'stopped', 'missing', 'denied',
    'conflict', 'ready', 'Needs-login', 'needs-login ', '', '한글'];
for (const phase of phases) for (const approval of bools) for (const off of bools) human(phase, approval, off);
counts([], undefined);
counts([0, 0, 1], [1, 1, 0]);
counts(Array(4096).fill(0), Array(4096).fill(1));
counts([1], [0]);

for (const value of [null, 0, false, {}, [], '', ' ', '\0', 'a|b\nc', '한글😀']) texts(value);
for (const limit of [oracle.NAME_CHARS, idLimit]) {
    for (const delta of [-1, 0, 1]) {
        const units = limit + delta;
        for (const char of ['a', '한', 'é']) texts(char.repeat(units));
        const emoji = '😀'.repeat(Math.floor(units / 2)) + 'a'.repeat(units % 2);
        texts(emoji);
        texts(' \uFEFF' + emoji + '\u2029\u00a0');
    }
}
const spaces = [...'\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
for (const space of spaces) {
    texts(space);
    texts(space + '😀' + space);
    texts('a' + space + 'b');
}
for (const near of ['\u0085', '\u180e', '\u200b', '\u202e', '\u2060', '\ufffe']) texts(' ' + near + ' ');

let state = Number(BigInt(seed) & 0xffffffffn);
const next = n => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor((state / 0x100000000) * n);
};
const pick = values => values[next(values.length)];
const alphabet = [...spaces, 'a', '한', '😀', 'é', '\u200b', '\0'];
for (let i = 0; i < Number(random); i++) {
    const length = next(216);
    const body = next(2) ? pick(alphabet).repeat(length)
        : Array.from({ length }, () => pick(alphabet)).join('');
    texts(pick(spaces).repeat(next(6)) + body + pick(spaces).repeat(next(6)));
    counts(Array.from({ length: next(64) }, () => next(2)),
        Array.from({ length: next(64) }, () => next(2)));
    human(pick(phases), Boolean(next(2)), Boolean(next(2)));
}
// Fixed cases (boundaries the random generator rarely makes), counted apart.
const generated = cases.length;
const generatedOutside = outsideUnion;
for (const door of bools) for (const a of bools) for (const b of bools) {
    for (const c of bools) for (const d of bools) listen(door, a, b, c, d);
}
for (const devices of [[], [0], [1], [0, 1, 0, 1, 1]]) {
    for (const states of [[], ...inviteStates.map(s => [s]), ['open', 'used', 'open', 'expired', 'revoked']]) {
        revocableCase(devices, states);
    }
}
revocableCase([], undefined);
for (const id of ['', 'a', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101)]) texts(id);
for (const name of ['', '   ', '\u00a0\u3000\ufeff', 'n'.repeat(80), 'n'.repeat(81), '  ' + 'n'.repeat(80) + '  ']) texts(name);
const trimmed = [0x9, 0xa, 0xb, 0xc, 0xd, 0x20, 0xa0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006,
    0x2007, 0x2008, 0x2009, 0x200a, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff];
for (const point of [...trimmed, 0x180e]) {
    const space = String.fromCodePoint(point);
    texts(space + 'name' + space);
}
for (const phase of servePhases) for (const approval of bools) for (const off of bools) human(phase, approval, off);
live(false, false);
live(true, false);
live(true, true);
for (const failed of bools) for (const before of bools) for (const after of bools) await settle(failed, before, after);
console.error(`${generated} generated + ${cases.length - generated} fixed; ${generatedOutside} phase cases outside the union dropped (KD-3)`);
console.log(JSON.stringify(cases));
