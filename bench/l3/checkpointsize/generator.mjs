const ttl = 1_800_000;
const files = 'wireWork.checkpoint.tooManyFiles';
const bytes = 'wireWork.checkpoint.totalTooBig';
const reasons = [
    {key: files, args: {max: 100, folder: '폴더📁'}},
    {key: bytes, args: {max: 20971520, file: 'x'}},
    {key: files}, {key: bytes}, undefined, {key: ''}, {key: files + ' '},
    {key: 'wireWork.checkpoint.timeout'}, {key: 'wireWork.checkpoint.largeFolder'},
    {key: '다름🚀', args: {n: -1, s: ''}},
];
const keys = ['', 'a', 'A', '폴더/👩🏽‍💻', 'e\u0301', 'é', 'x\0y\n', '__proto__', '길🧪'.repeat(8192)];
const check = (key, value) => ({kind: 0, key, value});
const note = (key, reason, value) => ({kind: 1, key, reason, value});
const begin = key => ({kind: 2, key});
const pending = key => ({kind: 3, key});
const done = value => ({kind: 4, value});
const notice = (key, shown) => ({kind: 5, key, value: +shown});

function mixed(seed, withNotice, count) {
    const ops = [], starts = [];
    const next = n => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        return (seed >>> 8) % n;
    };
    let now = 1_700_000_000_000;
    for (let i = 0; i < count; ++i) {
        const key = next(3) ? '폴더/' + next(320) : keys[next(keys.length - 1)];
        now += [0, 1, -1, 17, ttl - 1, ttl, ttl + 1][next(7)];
        switch (next(withNotice ? 8 : 7)) {
            case 0: case 1: ops.push(check(key, now)); break;
            case 2: case 3: ops.push(note(key, reasons[next(reasons.length)], now)); break;
            case 4: starts.push(i); ops.push(begin(key)); break;
            case 5: ops.push(pending(key)); break;
            case 6: ops.push(starts.length ? done(starts[next(starts.length)]) : pending(key)); break;
            case 7: ops.push(notice(key, next(2))); break;
        }
    }
    return ops;
}

export function* cases() {
    yield [];
    for (const key of keys) {
        for (const reason of reasons) {
            yield [check(key, 0), note(key, reason, 0), check(key, -1), check(key, ttl - 1),
                check(key, ttl), check(key, 0), note(key, reason, 5), check(key, ttl + 6)];
        }
        yield [pending(key), begin(key), begin(key), pending(key), done(2), pending(key),
            done(1), pending(key), begin(key), done(2), pending(key), done(1), pending(key)];
        yield [notice(key, false), notice(key, false), notice(key, true)];
        yield [notice(key, true), notice(key, false)];
    }
    for (const dt of [ttl - 1, ttl, ttl + 1]) {
        yield [note('k', reasons[1], -2), check('k', dt - 2)];
    }
    const full = Array.from({length: 256}, (_, i) => note('k' + i, reasons[i % 2], i));
    yield [...full, note('k0', reasons[2], 900), note('extra', undefined, 1), check('k0', 1)];
    yield [...full, note('k0', reasons[1], 900), note('extra', reasons[0], 1),
        check('k0', 1), check('k1', 1), check('extra', 1)];
    yield [...full, check('k128', 128 + ttl), note('k128', reasons[0], 0),
        ...Array.from({length: 600}, (_, i) => note('z' + i, reasons[3], i))];
    const all = Array.from({length: 2048}, (_, i) => notice('s' + i, i % 2));
    yield [...all, notice('s0', false), notice('s2048', true), notice('s0', false),
        notice('s1', false), notice('s2048', false)];
    for (let seed = 1; seed <= 12; ++seed) {
        yield mixed(seed, false, seed * 500);
        yield mixed(seed, true, seed * 500);
    }
}
