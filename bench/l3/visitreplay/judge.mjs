import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { pathToFileURL } from 'node:url';

// No Lair text is stored here: the judge cuts these line ranges out of the pinned files (run.py checks the first line
// of every range) and runs them.
const history = 'src/desktop/browser/history.ts';
const redactSource = 'src/desktop/browser/net-redact.ts';

const [mode, directory, target, seedArg, countArg] = process.argv.slice(2);
const read = name => readFileSync(join(directory, name), 'utf8');
const write = (name, value) => writeFileSync(join(directory, name), value);

if (mode === 'check') {
    const expected = JSON.parse(read('expected.json'));
    const lines = readFileSync(target, 'utf8').split('\n');
    assert.equal(lines.pop(), '');
    assert.equal(lines.length, expected.length, 'answer count');
    let differences = 0;
    for (const [i, line] of lines.entries()) {
        const columns = line.split('|');
        assert.equal(columns.length, 2);
        for (const [lane, got] of columns.entries()) {
            if (got !== expected[i].answer) {
                if (differences < 8) {
                    console.error(`case ${i} ${expected[i].label}, lane ${lane}: expected [${expected[i].answer.slice(0, 160)}], got [${got.slice(0, 160)}]`);
                }
                differences++;
            }
        }
    }
    console.log(`${lines.length} cases per lane, ${differences} differences`);
    process.exitCode = Number(differences !== 0);
} else {
    assert.equal(mode, 'prepare');
    const cut = path => {
        const lines = readFileSync(join(target, path), 'utf8').split(/\r?\n/);
        return (start, end) => lines.slice(start - 1, end).join('\n');
    };
    const slice = cut(history);
    const redact = cut(redactSource);
    // Observe decisions at their source sites. The original conditions and updates still execute.
    const observe = (text, from, to, times) => {
        assert.equal(text.split(from).length - 1, times, `instrumentation site: ${from}`);
        return text.split(from).join(to);
    };
    let parse = slice(279, 327);
    parse = observe(parse, 'if (!line) continue;', "if (!line) continue; current++; out[current] = 'S';", 1);
    parse = observe(parse, 'damaged = true; continue;', "damaged = true; out[current] = 'D'; continue;", 4);
    parse = observe(parse, '} else damaged = true;', "} else { damaged = true; out[current] = 'D'; }", 1);
    parse = observe(parse, 'header = true; continue;', "header = true; out[current] = 'H'; continue;", 1);
    parse = observe(parse, 'break;', "out[current] = 'X'; break;", 1);
    parse = observe(parse, 'state.rows.push(row);', "state.rows.push(row); positions.set(row, current); out[current] = 'K' + current;", 1);
    parse = observe(parse, 'row.title = clipTitle(value.title);', "row.title = clipTitle(value.title); out[positions.get(row)] = 'K' + current;", 1);
    const ts = `
const PREVIEW_HISTORY_ROW_LIMIT = 10000;
const PREVIEW_HISTORY_PAGE_LIMIT = 100;
${redact(5, 6)}
${redact(23, 37)}
${slice(16, 29)}
${slice(84, 92)}
${slice(94, 95)}
export { clipTitle, rowBytes, originIfKeepable, RANGE_MS };
export function keep(rows, ids) {
    const state = { rows };
    const pending = new Map(), last = new Map(), rebuildIndex = () => {};
${slice(231, 238)}
    dropRows(state, ids);
    return [state.bytes, ...state.rows.map(row => row.index)];
}
export function expire(rows, cutoffAt) {
    const now = () => cutoffAt + EXPIRE_MS;
    const state = { rows };
    let dropped = 0;
    const dropRows = (_, ids) => { dropped = ids.size; };
    const markChanged = () => {}, scheduleFlush = () => {};
${slice(241, 250)}
    expire(state);
    return dropped;
}
export function limit(rows) {
    const state = { rows, bytes: rows.reduce((sum, row) => sum + rowBytes(row), 0) };
    let drop = 0;
    const dropRows = (_, ids) => { drop = ids.size; };
    const markChanged = () => {};
${slice(252, 265)}
    enforceLimits(state);
    return drop;
}
export function playback(text, cutoffAt, n) {
    const state = { scope: 'scope' };
    const now = () => cutoffAt + EXPIRE_MS;
    const rebuildIndex = () => {}, enforceLimits = () => {};
    const positions = new Map();
    const out = Array(n).fill('X');
    let current = -1;
${parse}
    parse(state, text);
    return { header: +state.fileReady, fileLines: state.fileLines, needRewrite: +state.needRewrite, fates: out,
        rows: state.rows.map(row => ({ line: positions.get(row), url: row.url, title: row.title })) };
}
export function remove(rows, target, at, broken, needRewrite, buffered) {
    const state = { rows, index: new Map(), broken, needRewrite, buffer: buffered ? ['x'] : [] };
    let outcome;
    let indices = [];
    const now = () => at;
    const dropRows = (_, ids) => {
        outcome = 'broken-drop';
        indices = rows.filter(row => ids.has(row.id)).map(row => row.index);
    };
    const flushPending = () => { outcome = 'flush'; };
    const persist = () => false;
    const rewrite = () => { outcome = 'rewrite'; return false; };
    const scheduleFlush = () => {};
${slice(380, 408)}
    applyRemove(state, target);
    return { indices, outcome: outcome ?? (broken ? 'broken-none' : 'done') };
}
`;
    write('oracle.mjs', stripTypeScriptTypes(ts));
    const oracle = await import(pathToFileURL(join(directory, 'oracle.mjs')).href);
    // The redact function is the exported one of the cut text.
    const { redactUrlQuery } = oracle;
    generate(oracle, redactUrlQuery, Number(seedArg), Number(countArg));
}

function generate(oracle, redactUrlQuery, seed, trials) {
    const cases = [], expected = [];
    const add = (input, output, label = input[0]) => {
        cases.push(input.join(' '));
        expected.push({ answer: output.join(' '), label });
    };
    const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
    let state = seed >>> 0;
    const rand = n => {
        state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
        return (state >>> 8) % n;
    };
    const pick = list => list[rand(list.length)];

    // KD-1: a surrogate pair straddling unit 300 of the redacted title is dropped whole by the port.
    let kd = 0;
    const whole = text => /[\uD800-\uDBFF]$/.test(text) ? text.slice(0, -1) : text;
    const clipped = value => {
        const native = oracle.clipTitle(value);
        const prefix = whole(native);
        if (prefix !== native) {
            let scalars = '';
            for (const char of redactUrlQuery(value)) {
                if (scalars.length + char.length > 300) break;
                scalars += char;
            }
            assert.equal(prefix, scalars);
            kd++;
        }
        return { prefix, label: prefix === native ? 'clip' : 'KD-1 clip' };
    };
    const title = value => {
        const url = 'https://예.test/𐀀';
        add(['units', hex(url), hex(value)], [oracle.rowBytes({ url, title: value })]);
        const { prefix, label } = clipped(value);
        add(['clip', hex(value)], [hex(prefix)], label);
        add(['units', hex(url), hex(prefix)], [oracle.rowBytes({ url, title: prefix })], 'clipped units');
    };

    const rowsOf = units => units.map((unit, index) => ({
        index, id: String(index), url: '', title: { length: unit - 64 },
    }));
    const keep = (units, flags) => add(['keep', units.length, ...units.flatMap((u, i) => [u, +flags[i]])],
        oracle.keep(rowsOf(units), new Set(rowsOf(units).filter(row => flags[row.index]).map(row => row.id))));
    const expire = (ats, cutoff) => add(['expire', cutoff, ats.length, ...ats],
        [oracle.expire(ats.map((at, i) => ({ at, id: String(i) })), cutoff)]);
    const limit = units => {
        const drop = oracle.limit(rowsOf(units));
        const total = units.reduce((a, b) => a + b, 0);
        if (units.length <= 10000 && total <= 8 * 1024 * 1024) {
            assert.equal(drop, 0);
        } else {
            const remaining = units.slice(drop).reduce((a, b) => a + b, 0);
            assert(drop > 0 && drop <= units.length);
            assert(units.length - drop <= 9000 && remaining <= 7 * 1024 * 1024);
            assert(units.length - drop + 1 > 9000 || remaining + units[drop - 1] > 7 * 1024 * 1024);
        }
        add(['limit', units.length, ...units], [drop]);
    };

    const secrets = ['token', 'key', 'secret', 'auth', 'authorization', 'session', 'sessionid', 'sid', 'code', 'sig',
        'signature', 'credential', 'otp', 'jwt', 'password', 'passwd', 'passcode', 'pwd', 'pass', 'apikey',
        'accesstoken', 'refreshtoken', 'idtoken', 'authcode', 'authorizationcode', 'verificationcode', 'clientsecret'];
    const names = [...secrets, 'TOKEN', 'my_token', 'x-key', 'a_b-secret', 'access_token', '%74oken', 'to%6Ben',
        'p%61ss', '%zztoken', 'token%', 'q', 'tokens', 'monkey', 'xaccesstoken', 'é_token', '%ff_key', '한'];
    const query = () => '?' + Array.from({ length: rand(3) + 1 },
        () => pick(names) + pick(['=abc', '=', '=***', '=값', '', '=a=b'])).join('&') + pick(['', '', '#f', '#?token=1']);
    const address = () => 'https://example.test/p' + pick(['', query(), query(), '#x' + query()]);
    const heading = () => pick(['방문😀', '', 'page ' + query(), query() + ' tail', 'x'.repeat(280 + rand(30)) + query(),
        query() + 'y'.repeat(290 + rand(30)), 'a'.repeat(299) + '😀' + query()]);

    const meta = { k: 'm', v: 1, scope: 'scope' };
    const visit = (id, at = 5, url = 'https://example.test/', title = '방문😀') => ({ k: 'v', id, url, title, at, who: 'user' });
    const update = (id, title = '새 제목') => ({ k: 't', id, title });
    const replay = (records, newline = true, cutoff = 5) => {
        const text = records.map(r => typeof r === 'string' ? r : JSON.stringify(r)).join('\n') + (newline ? '\n' : '');
        assert(text.length);
        const fields = [];
        for (const line of text.split('\n').filter(Boolean)) {
            let r;
            try { r = JSON.parse(line); } catch { r = null; }
            let kind = 0, ok = false;
            if (r && typeof r === 'object') {
                if (r.k === 'm' && r.v === 1 && r.scope === 'scope') kind = 1;
                else if (r.k === 'v') {
                    kind = 2;
                    ok = typeof r.id === 'string' && typeof r.url === 'string' &&
                        oracle.originIfKeepable(r.url) !== null && typeof r.title === 'string' &&
                        Number.isFinite(r.at) && (r.who === 'user' || r.who === 'agent');
                } else if (r.k === 't') {
                    kind = 3;
                    ok = typeof r.id === 'string' && typeof r.title === 'string';
                } else kind = 4;
            }
            const string = v => typeof v === 'string' ? v : '';
            fields.push([kind, +ok, hex(string(r?.id)), hex(string(r?.url)), hex(string(r?.title)),
                Number.isFinite(r?.at) ? r.at : 0, r?.who === 'agent' ? 2 : 1]);
        }
        const result = oracle.playback(text, cutoff, fields.length);
        const rows = result.rows.map(row => {
            const t = whole(row.title);
            if (t !== row.title) kd++;
            return `${row.line}:${hex(row.url)}:${hex(t)}`;
        });
        add(['replay', cutoff, +text.endsWith('\n'), fields.length, ...fields.flat()],
            [result.header, result.fileLines, result.needRewrite, ...result.fates, ';', ...rows]);
    };
    const actors = ['all', 'user', 'agent'];
    const ranges = ['hour', 'day', 'week', 'month', 'all'];
    const byRange = (whos, ats, who, range, now) => {
        const rows = ats.map((at, index) => ({ index, id: String(index), who: actors[whos[index]], at }));
        const target = { who: actors[who], range: ranges[range] };
        add(['range', who, range, now, ats.length, ...ats.flatMap((at, i) => [at, whos[i]])],
            oracle.remove(rows, target, now, false, false, false).indices);
    };
    const byId = (ids, wanted) => add(['ids', ids.length, ...ids.map(hex), wanted.length, ...wanted.map(hex)],
        oracle.remove(ids.map((id, index) => ({ id, index })), { ids: wanted }, 0, false, false, false).indices);

    for (const value of ['', 'a', 'é한😀', 'x'.repeat(298) + '😀z', 'x'.repeat(299) + '😀z',
                         'x'.repeat(300) + '😀', 'x'.repeat(301), '한'.repeat(301), '😀'.repeat(151)]) title(value);
    add(['units', '-', '-'], [oracle.rowBytes({ url: '', title: '' })]);
    assert.equal(kd, 1);
    keep([], []);
    keep([64, 65, 66], [false, true, false]);
    keep([64, 65], [true, true]);
    expire([], 5);
    expire([4, 5, 3, 6], 5);
    expire([4, 4], 5);
    limit([]);
    limit(Array(10000).fill(64));
    limit(Array(10001).fill(64));
    limit([8388607]);
    limit([8388608]);
    limit([8388609]);
    limit([...Array(8191).fill(1024), 1023]);
    limit(Array(8192).fill(1024));
    limit([...Array(8191).fill(1024), 1025]);
    limit([1048577, 7340032]);
    limit([1048576, 7340033]);
    limit([...Array(10000).fill(1024), 1024]);
    replay([]);
    replay(['{', '', 'null', meta, visit('a'), update('a'), update('a', 'last')]);
    replay([visit('a'), meta, 'bad']);
    replay(['[]', meta]);
    replay([{ ...meta, v: 2 }, meta]);
    replay([meta, visit('a')], false);
    replay([meta, visit('a'), update('missing')]);
    replay([meta, visit('a'), update('missing'), update('a', 3)]);
    replay([meta, visit('', 4), visit(''), visit(''), update(''), meta]);
    replay([meta, { ...visit('a'), url: 'file:///bad' }, visit('a'), '{']);
    byId(['a', '나', 'a', ''], ['a', 'a', '']);
    byId([], []);
    byId(['x'], []);
    byRange([1, 2], [-(2n ** 63n), 0], 0, 4, 0);
    const now = 3_000_000_000;
    for (const [range, name] of ranges.entries()) {
        const from = now - (oracle.RANGE_MS[name] ?? 0);
        for (let who = 0; who < actors.length; who++) byRange([1,2,1,2], [from-1,from,from,from+1], who, range, now);
    }
    for (const broken of [false, true]) for (const selected of [0, 1, 3]) {
        for (const rewrite of [false, true]) for (const buffered of [false, true]) {
            const ids = Array.from({ length: selected }, (_, index) => String(index));
            const result = oracle.remove(ids.map((id, index) => ({ id, index })), { ids }, 0, broken, rewrite, buffered);
            add(['outcome', +broken, selected, +rewrite, +buffered], [result.outcome]);
        }
    }

    for (let i = 0; i < trials; i++) {
        const chars = ['a', 'é', '한', '😀', '\0', '𐀀'];
        const plain = Array.from({ length: rand(360) }, () => chars[rand(chars.length)]).join('');
        title(pick([plain, plain, heading(), plain.slice(0, 40) + query()]));
        const units = Array.from({ length: rand(30) }, () => 64 + rand(2_000_000));
        keep(units, units.map(() => rand(3) === 0));
        limit(units);
        const ats = units.map(() => rand(20) - 10);
        expire(ats, rand(20) - 10);
        byRange(ats.map(() => 1 + rand(2)), ats, rand(3), rand(5), rand(100));
        const ids = ['a', '', '한', '😀', 'same'];
        byId(units.map(() => ids[rand(ids.length)]), ids.filter(() => rand(2)));
        const records = Array.from({ length: rand(25) + 1 }, () => {
            const id = ids[rand(ids.length)];
            const url = rand(2) ? 'https://example.test/' : address();
            const name = rand(2) ? '방문😀' : heading();
            return pick(['{', meta, visit(id, rand(12), url, name), visit(id, rand(12), url, name), update(id),
                update(id, heading()), { k: '?' }, 'null', { ...visit(id), who: 3 }, update(id, 3), '[]',
                { ...visit(id, rand(12), url, name), who: 'agent' }]);
        });
        if (rand(4)) records.unshift(meta);
        replay(records, rand(4) !== 0);
    }

    // ---- fixed cases (LMAPWXWY-T1) and the redaction edges
    const before = cases.length;
    const codes = [...Array(32).keys(), 0x7f, 0x2028, 0x2029, 0xfeff, 0x22, 0x5c];
    for (const code of codes) {
        const c = String.fromCharCode(code);
        for (const place of [x => c, x => c + x, x => x + c, x => x.slice(0, 2) + c + x.slice(2)]) {
            const id = place('abcd'), url = 'https://example.test/?' + place('token') + '=v&q=' + place('word');
            const name = place('see ?key=1');
            replay([meta, visit(id, 5, url, name), update(id, place('t?pwd=2'))]);
            title(name);
            add(['units', hex(url), hex(name)], [oracle.rowBytes({ url, title: name })]);
            byId([id, 'abcd'], [id]);
        }
    }
    for (const name of names) {
        replay([meta, visit('a', 5, `https://example.test/?${name}=v`)]);
        replay([meta, visit('a', 5, 'https://example.test/', `see ?${name}=v`)]);
        replay([meta, visit('a'), update('a', `see ?q=1&${name}=v#end`)]);
    }
    for (const fill of [280, 289, 290, 291, 293, 294, 297, 300, 301]) {
        title('x'.repeat(fill) + '?token=abcdefgh');
        title('?token=' + 'a'.repeat(20) + 'x'.repeat(fill));
        title('?token=&q=' + 'x'.repeat(fill - 10) + '😀z');
        replay([meta, visit('a', 5, 'https://example.test/', 'x'.repeat(fill) + '?token=abcdefgh')]);
    }
    replay([meta]);
    replay([meta], false);
    replay([''], true);
    replay([meta, { who: 'user' }, { k: 'v', who: 'user' }, { k: 't', id: 'none', title: 'x' }, { k: 't' }]);
    replay([meta, visit('a', 5, 'https://example.test/?token=***', '?key=***'), update('a', '?key=***')]);
    replay([meta, visit('a'), update('a', '?key=1'), update('a', 'plain')]);
    replay([meta, visit('a', 5, 'https://example.test/?key=1')]);
    for (const length of [299, 300, 301]) replay([meta, visit('a'), update('a', 'z'.repeat(length))]);
    keep([], []);
    keep([64], [false]);
    keep([64], [true]);
    expire([], 0);
    limit([]);
    byId([], ['a']);
    for (let range = 0; range < ranges.length; range++) for (let who = 0; who < actors.length; who++) byRange([], [], who, range, 0);
    const fixed = cases.length - before;

    write('cases.txt', cases.join('\n') + '\n');
    write('expected.json', JSON.stringify(expected));
    console.log(`${cases.length} cases prepared (${before} base, ${fixed} fixed), ${kd} KD-1 inputs checked by scalar-prefix spec (seed ${seed})`);
}
