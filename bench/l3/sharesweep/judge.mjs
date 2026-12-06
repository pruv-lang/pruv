// Execute the pinned ShareStore with an in-memory filesystem and a controlled clock.
import assert from 'node:assert/strict';
import * as crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';

const [copy, seed = '1', rounds = '1000'] = process.argv.slice(2);
function source(path) {
    return copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
        'git', ['-C', join(homedir(), 'Projects/lair'), 'show', 'b7af0679:' + path],
        { encoding: 'utf8' });
}
const format = source('src/shared/share-format.ts');
const store = source('src/backend/share-store.ts');
const strip = text => stripTypeScriptTypes(text).replace(/^export /gm, '');
// Lower the constructor's parameter properties before Node strips the types.
const properties = [];
const executableStore = store.replace(/^import .*;\r?$/gm, '')
    .replace(/(constructor\([\s\S]*?\) \{)/, constructor =>
        constructor.replace(/private readonly (\w+):/g, (_, name) => {
            properties.push(name);
            return name + ':';
        }) + properties.map(name => 'this.' + name + ' = ' + name + ';').join('\n'));
assert.deepEqual(properties, ['hasSession', 'log', 'unavailable', 'onRemoved']);
const files = new Map();
let now = 1_800_000_000_000;
class Clock extends Date {
    constructor(...args) { super(...(args.length ? args : [now])); }
    static now() { return now; }
}
const deps = {
    Date: Clock, join, gzipSync,
    randomBytes: crypto.randomBytes, createCipheriv: crypto.createCipheriv,
    mkdirSync() {}, chmodSync() {}, setInterval: () => ({}), clearInterval() {},
    readdirSync: folder => [...files.keys()].map(path => path.slice(folder.length + 1)),
    readFileSync(path) {
        if (!files.has(path)) throw Object.assign(new Error(path), { code: 'ENOENT' });
        return files.get(path);
    },
    existsSync: path => files.has(path),
    statSync: () => ({ isFile: () => true }),
    rmSync: path => files.delete(path),
};
const { ShareStore, validMeta, days, dayMs } = new Function(
    ...Object.keys(deps),
    strip(format) + '\n' + strip(executableStore) +
    '\nreturn { ShareStore, validMeta, days: SHARE_EXPIRY_DAYS, dayMs: DAY_MS };',
)(...Object.values(deps));

const cases = [];
function add(kind, label, input, expected) {
    cases.push({ label, input: [kind, ...input].join(' '), expected: String(expected) });
}
let state = Number(seed) >>> 0;
function random(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}

const goodId = 'a'.repeat(22);
const iso = time => new Date(time).toISOString();
const metadata = {
    v: 1, id: goodId, sessionId: 'session', title: '', publicTitle: '',
    createdAt: iso(now), expiresAt: iso(now + 1), key: 'a'.repeat(43),
    size: 0, turns: 0, files: 0, masked: false, opens: 0,
};
const breakFlags = [
    meta => { meta.id = 'b'.repeat(22); },
    () => {},
    meta => { meta.sessionId = false; },
    meta => { meta.title = 0; },
    meta => { meta.publicTitle = 0; },
    meta => { meta.createdAt = 0; },
    meta => { meta.expiresAt = 0; },
    meta => { meta.expiresAt = 'invalid'; },
    meta => { meta.key = 0; },
    meta => { meta.key = '!'; },
    meta => { meta.size = NaN; },
    meta => { meta.turns = Infinity; },
    meta => { meta.files = NaN; },
    meta => { meta.masked = 0; },
    meta => { meta.opens = Infinity; },
];
function valid(v, flags, label) {
    const id = flags[1] ? goodId : '!';
    const meta = { ...metadata, v, id };
    for (let i = flags.length - 1; i >= 0; i--) {
        if (!flags[i]) breakFlags[i](meta);
    }
    add('V', label, [v, ...flags], Number(validMeta(meta, id)));
}
const all = breakFlags.map(() => 1);
valid(1, all, 'all flags on');
for (let i = 0; i < all.length; i++) valid(1, all.map((f, j) => i === j ? 0 : f), 'flag off ' + i);
for (const v of [-1, 0, 2]) valid(v, all, 'invalid version ' + v);
for (let i = 0; i < Number(rounds); i++) {
    valid(1, all.map(() => random(4) ? -1 : 0), 'random flags ' + i);
}

for (const offset of [-86400000, -2, -1, 0, 1, 2, 86400000]) {
    const meta = { ...metadata, expiresAt: iso(now + offset) };
    for (const has of [0, -1, 1]) {
        const reasons = [];
        const subject = new ShareStore('/data', () => Boolean(has), undefined, undefined,
            removed => reasons.push(...removed.map(item => item.reason)));
        subject.shares.set(meta.id, meta);
        subject.remove = async id => { subject.shares.delete(id); };
        subject.sweep();
        const code = reasons.length ? { expired: 1, 'no-session': 2 }[reasons[0]] : 0;
        files.clear();
        files.set('/data/shares/' + meta.id + '.json', JSON.stringify(meta));
        files.set('/data/shares/' + meta.id + '.bin', '');
        const startupReasons = [];
        const startup = new ShareStore('/data', () => Boolean(has), undefined, undefined,
            removed => startupReasons.push(...removed.map(item => item.reason)));
        startup.open();
        assert.deepEqual(startupReasons, reasons);
        assert.equal(Boolean(startup.get(meta.id)), code === 0);
        add('S', 'sweep ' + offset + '/' + has, [now + offset, now, has], code);
    }
    for (const filter of [0, -1, 1]) for (const match of [0, -1, 1]) {
        const subject = new ShareStore('/data', () => true);
        subject.shares.set(meta.id, meta);
        const session = filter ? (match ? meta.sessionId : 'other') : undefined;
        add('K', 'list filter ' + offset + '/' + filter + '/' + match,
            [now + offset, now, filter, match], subject.list(session).length);
    }
}

function order(created, ranks, label) {
    // Use a separate map key so repeated ranks exercise stable equal-ID comparisons.
    const ids = [...new Set(ranks)].map(rank => 'id_' + String(rank).padStart(5, '0'))
        .sort((a, b) => a.localeCompare(b));
    const orderedRanks = [...new Set(ranks)].sort((a, b) => a - b);
    const idByRank = new Map(orderedRanks.map((rank, i) => [rank, ids[i]]));
    const subject = new ShareStore('/data', () => true);
    created.forEach((time, i) => subject.shares.set(i, {
        ...metadata, id: idByRank.get(ranks[i]), createdAt: iso(time), index: i,
    }));
    add('O', label, [created.length, ...created, ...ranks],
        subject.list().map(meta => meta.index).join(','));
}
order([], [], 'empty order');
order([1], [0], 'singleton');
order([1, 2, 1, 1], [2, 2, 0, 0], 'timestamp, rank and stable ties');
order([2, 2, 1, 1], [0, 1, 0, 1], 'already ordered');
order([1, 1, 2, 2], [1, 0, 1, 0], 'reverse order');
for (let i = 0; i < Number(rounds); i++) {
    const n = random(201);
    const created = Array.from({ length: n }, () => random(41));
    const ranks = Array.from({ length: n }, () => random(67));
    order(created, ranks, 'random order ' + i);
}

for (const day of days) {
    for (const created of [0, 1, now, 8_640_000_000_000_000 - day * dayMs]) {
        now = created;
        const subject = new ShareStore('/data', () => true);
        subject.writeAtomic = async () => {};
        const meta = await subject.create({
            sessionId: 'session', title: '', expiryDays: day,
            envelope: { v: 1, title: '', masked: false, turns: [], files: [] },
        });
        add('E', 'real create ' + created + '/' + day, [created, day], Date.parse(meta.expiresAt));
    }
    now = 1_800_000_000_000;
    // Date's range ends below 2^53. Evaluate the source arithmetic with BigInt
    // in this part of the port's integer domain to avoid Number rounding.
    const sum = store.match(/new Date\((created\.getTime\(\) \+ input\.expiryDays \* DAY_MS)\)\.toISOString/);
    assert.ok(sum, 'ShareStore.create expiry expression changed');
    const expiry = new Function('created', 'input', 'DAY_MS', 'return ' + sum[1]);
    for (const created of [9007199254740990n, 9007199254740991n]) {
        add('E', 'extended integer expiry ' + created + '/' + day, [created, day],
            expiry({ getTime: () => created }, { expiryDays: BigInt(day) }, BigInt(dayMs)));
    }
}

for (const revoked of [0, -1, 1]) for (const kind of [0, 1, 2]) for (const live of [0, -1, 1]) {
    // Run open's exact filter in isolation so independent flags can be tested
    // even for combinations that cannot come from a single filesystem name.
    const expression = store.match(/const stale = (names\.filter\([^\n]+\));/);
    assert.ok(expression, 'ShareStore.open stale filter changed');
    const stale = new Function('names', 'REVOKED_FILE', 'live', 'return ' + expression[1]);
    const name = 'share' + ['.tmp', '.json', '.bin'][kind];
    add('N', 'stale ' + revoked + '/' + kind + '/' + live, [revoked, kind, live],
        stale([name], revoked ? name : 'revoked.json', new Set(live ? ['share'] : [])).length);
}

console.log(JSON.stringify(cases));
