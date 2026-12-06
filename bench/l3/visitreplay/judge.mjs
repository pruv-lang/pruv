import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { pathToFileURL } from 'node:url';

const source = 'src/desktop/browser/history.ts';
const excerpts = [
  [
    15,
    [
      "const VERSION = 1;"
    ]
  ],
  [
    18,
    [
      "const URL_LIMIT = 8192;",
      "const TITLE_LIMIT = 300;",
      "const MAX_ROWS = PREVIEW_HISTORY_ROW_LIMIT;",
      "const TARGET_ROWS = Math.floor(MAX_ROWS * 0.9);",
      "const MAX_BYTES = 8 * 1024 * 1024;",
      "const TARGET_BYTES = 7 * 1024 * 1024;",
      "const EXPIRE_MS = 90 * 24 * 3600_000;"
    ]
  ],
  [
    28,
    [
      "const RANGE_MS = { hour: 3600_000, day: 24 * 3600_000, week: 7 * 24 * 3600_000, month: 28 * 24 * 3600_000 } as const;"
    ]
  ],
  [
    83,
    [
      "function originIfKeepable(url: string): string | null {",
      "  if (url.length > URL_LIMIT) return null;",
      "  try {",
      "    const parsed = new URL(url);",
      "    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null;",
      "    if (parsed.username || parsed.password) return null;",
      "    return parsed.origin === 'null' ? '' : parsed.origin;",
      "  } catch { return null; }",
      "}",
      "",
      "const clipTitle = (title: string): string => title.length > TITLE_LIMIT ? title.slice(0, TITLE_LIMIT) : title;",
      "const rowBytes = (row: Row): number => row.url.length + row.title.length + 64;"
    ]
  ],
  [
    231,
    [
      "    state.rows = state.rows.filter(row => !ids.has(row.id));",
      "    state.bytes = state.rows.reduce((sum, row) => sum + rowBytes(row), 0);"
    ]
  ],
  [
    241,
    [
      "    const cutoff = now() - EXPIRE_MS;",
      "    let count = 0;",
      "    while (count < state.rows.length && (state.rows[count]?.at ?? cutoff) < cutoff) count++;"
    ]
  ],
  [
    251,
    [
      "  function enforceLimits(state: ScopeState): void {",
      "    if (state.rows.length <= MAX_ROWS && state.bytes <= MAX_BYTES) return;",
      "    let rows = state.rows.length;",
      "    let bytes = state.bytes;",
      "    const ids = new Set<string>();",
      "    for (const row of state.rows) {",
      "      if (rows <= TARGET_ROWS && bytes <= TARGET_BYTES) break;",
      "      ids.add(row.id);",
      "      rows--;",
      "      bytes -= rowBytes(row);",
      "    }",
      "    dropRows(state, ids);",
      "    markChanged(state, 'remove');",
      "  }"
    ]
  ],
  [
    278,
    [
      "  function parse(state: ScopeState, text: string | null): void {",
      "    state.rows = [];",
      "    state.fileLines = 0;",
      "    state.fileReady = false;",
      "    state.needRewrite = false;",
      "    if (text) {",
      "      const cutoff = now() - EXPIRE_MS;",
      "      const byId = new Map<string, Row>();",
      "      let header = false;",
      "      let damaged = !text.endsWith('\\n');",
      "      let count = 0;",
      "      for (const line of text.split('\\n')) {",
      "        if (!line) continue;",
      "        let value: Record<string, unknown> | null = null;",
      "        try { value = JSON.parse(line) as Record<string, unknown> | null; } catch { damaged = true; continue; }",
      "        if (!value || typeof value !== 'object') { damaged = true; continue; }",
      "        if (!header) {",
      "          // 첫 줄이 이 범위의 메타 줄이 아니면 낯선 파일이라 읽지 않고 다시 쓴다",
      "          if (value.k === 'm' && value.v === VERSION && value.scope === state.scope) { header = true; continue; }",
      "          break;",
      "        }",
      "        count++;",
      "        if (value.k === 'v') {",
      "          const { id, url, title, at, who, sid } = value;",
      "          const origin = typeof url === 'string' ? originIfKeepable(url) : null;",
      "          if (typeof id !== 'string' || origin === null || typeof url !== 'string' || typeof title !== 'string' || typeof at !== 'number' || !Number.isFinite(at)",
      "            || (who !== 'user' && who !== 'agent') || byId.has(id)) { damaged = true; continue; }",
      "          if (at < cutoff) { damaged = true; continue; }",
      "          const row: Row = { id, url, title: clipTitle(title), at, who, origin };",
      "          if (typeof sid === 'string') row.sid = sid;",
      "          byId.set(id, row);",
      "          state.rows.push(row);",
      "        } else if (value.k === 't') {",
      "          const row = typeof value.id === 'string' ? byId.get(value.id) : undefined;",
      "          if (row && typeof value.title === 'string') row.title = clipTitle(value.title);",
      "        } else damaged = true;",
      "      }",
      "      state.fileReady = header;",
      "      state.fileLines = header ? count : 0;",
      "      state.needRewrite = !header || damaged || state.fileLines > state.rows.length * 2;",
      "    }"
    ]
  ],
  [
    375,
    [
      "  function applyRemove(state: ScopeState, target: PreviewHistoryDeleteTarget): HistoryRemoveResult {",
      "    const has = (url: string): boolean => state.index.has(url);",
      "    const ids = new Set<string>();",
      "    if ('ids' in target) {",
      "      const wanted = new Set(target.ids);",
      "      for (const row of state.rows) if (wanted.has(row.id)) ids.add(row.id);",
      "    } else {",
      "      const from = target.range === 'all' ? -Infinity : now() - RANGE_MS[target.range];",
      "      for (const row of state.rows) if ((target.who === 'all' || row.who === target.who) && row.at >= from) ids.add(row.id);",
      "    }",
      "    // 읽지 못한 범위는 원본을 못 바꾸니 메모리에서만 지우고 실패로 답한다",
      "    if (state.broken) {",
      "      if (ids.size) dropRows(state, ids);",
      "      return { ok: false, removed: ids.size, has };",
      "    }",
      "    if (!ids.size) {",
      "      // 지울 줄이 없어도 앞서 실패한 다시 쓰기나 안 쓴 버퍼가 남았으면 먼저 확정한다(앞 실패 뒤 재시도가 거짓 성공하지 않게)",
      "      if (!state.needRewrite && !state.buffer.length) return { ok: true, removed: 0, has };",
      "      flushPending(state);",
      "      const settled = persist(state);",
      "      if (!settled) scheduleFlush();",
      "      return { ok: settled, removed: 0, has };",
      "    }",
      "    dropRows(state, ids);",
      "    // 지운 줄이 버퍼로 되살아나지 않게 바로 동기로 다시 쓴다(버퍼도 이때 비워진다)",
      "    const ok = rewrite(state);",
      "    if (!ok) scheduleFlush();",
      "    return { ok, removed: ids.size, has };",
      "  }"
    ]
  ]
];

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
    const pinned = readFileSync(join(target, source), 'utf8').split(/\r?\n/);
    const verified = new Map();
    for (const [start, lines] of excerpts) {
        for (const [offset, wanted] of lines.entries()) {
            const number = start + offset;
            assert.equal(pinned[number - 1], wanted, `Lair line ${number}`);
            verified.set(number, pinned[number - 1]);
        }
    }
    const slice = (start, end) => Array.from({ length: end - start + 1 }, (_, offset) => {
        assert(verified.has(start + offset));
        return verified.get(start + offset);
    }).join('\n');
    // Observe decisions at their source sites. The original conditions and updates still execute.
    const replay = slice(278, 318)
        .replace('if (!line) continue;', 'if (!line) continue; current++; out[current] = -2;')
        .replaceAll('damaged = true;', '{ damaged = true; out[current] = -1; }')
        .replace('break;', 'out[current] = -3; break;')
        .replace('state.rows.push(row);', 'state.rows.push(row); positions.set(row, current); out[current] = current;')
        .replace("if (row && typeof value.title === 'string') row.title = clipTitle(value.title);",
                 "if (row && typeof value.title === 'string') { row.title = clipTitle(value.title); out[positions.get(row)] = current; }");
    const ts = `
const PREVIEW_HISTORY_ROW_LIMIT = 10000;
${slice(15,15)}
${slice(18,24)}
${slice(28,28)}
${slice(83,94)}
export { clipTitle, rowBytes, originIfKeepable, RANGE_MS };
export function keep(rows, ids) {
    const state = { rows };
    ${slice(231,232)}
    return [state.bytes, ...state.rows.map(row => row.index)];
}
export function expire(rows, cutoffAt) {
    const now = () => cutoffAt + EXPIRE_MS;
    const state = { rows };
    ${slice(241,243)}
    return count;
}
export function limit(rows) {
    const state = { rows, bytes: rows.reduce((sum, row) => sum + rowBytes(row), 0) };
    let drop = 0;
    const dropRows = (_, ids) => { drop = ids.size; };
    const markChanged = () => {};
    ${slice(251,264)}
    enforceLimits(state);
    return drop;
}
export function playback(text, cutoffAt, n) {
    const state = { scope: 'scope' };
    const now = () => cutoffAt + EXPIRE_MS;
    const positions = new Map();
    const out = Array(n).fill(-3);
    let current = -1;
    ${replay}
    }
    parse(state, text);
    return [+state.fileReady, state.fileLines, +state.needRewrite, ...out];
}
export function remove(rows, target, at, broken, needRewrite, buffered) {
    const state = { rows, index: new Map(), broken, needRewrite, buffer: buffered ? ['x'] : [] };
    let outcome;
    let indices = [];
    const now = () => at;
    const dropRows = (_, ids) => {
        outcome = 1;
        indices = rows.filter(row => ids.has(row.id)).map(row => row.index);
    };
    const flushPending = () => { outcome = 3; };
    const persist = () => false;
    const rewrite = () => { outcome = 4; return false; };
    const scheduleFlush = () => {};
    ${slice(375,403)}
    const result = applyRemove(state, target);
    return { indices, outcome: outcome ?? (result.ok ? 2 : 0) };
}`;
    write('oracle.mjs', stripTypeScriptTypes(ts));
    const oracle = await import(pathToFileURL(join(directory, 'oracle.mjs')).href);
    generate(oracle, Number(seedArg), Number(countArg));
}

function generate(oracle, seed, trials) {
    const cases = [], expected = [];
    const add = (input, output, label = input[0]) => {
        cases.push(input.join(' '));
        expected.push({ answer: output.join(' '), label });
    };
    const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
    const vec = values => [values.length, ...values];
    let state = seed >>> 0;
    const rand = n => {
        state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
        return (state >>> 8) % n;
    };
    let kd = 0;
    const title = value => {
        const url = 'https://예.test/𐀀';
        add(['units', hex(url), hex(value)], [oracle.rowBytes({ url, title: value })]);
        const native = oracle.clipTitle(value);
        let prefix = native;
        if (native !== Buffer.from(native).toString('utf8')) {
            // KD-1 spec uses whole Unicode scalar values, measured in UTF-16.
            prefix = '';
            for (const char of value) {
                if (prefix.length + char.length > 300) break;
                prefix += char;
            }
            assert.equal(native.slice(0, -1), prefix);
            assert.equal(oracle.rowBytes({ url, title: native }), oracle.rowBytes({ url, title: prefix }) + 1);
            kd++;
        }
        add(['clip', hex(value)], [Buffer.byteLength(prefix)], prefix === native ? 'clip' : 'KD-1 clip');
        add(['units', hex(url), hex(prefix)], [oracle.rowBytes({ url, title: prefix })],
            prefix === native ? 'clipped units' : 'KD-1 clipped units');
    };
    const rowsOf = units => units.map((unit, index) => ({
        index, id: String(index), url: '', title: { length: unit - 64 },
    }));
    const keep = (units, flags) => add(['keep', ...vec(units), ...flags.map(Number)],
        oracle.keep(rowsOf(units), new Set(rowsOf(units).filter(row => flags[row.index]).map(row => row.id))));
    const expire = (ats, cutoff) => add(['expire', cutoff, ...vec(ats)],
        [oracle.expire(ats.map(at => ({ at })), cutoff)]);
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
        add(['limit', ...vec(units)], [drop]);
    };
    const meta = { k: 'm', v: 1, scope: 'scope' };
    const visit = (id, at = 5) => ({ k: 'v', id, url: 'https://example.test/', title: '방문😀', at, who: 'user' });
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
            fields.push([kind, +ok, hex(typeof r?.id === 'string' ? r.id : ''), Number.isFinite(r?.at) ? r.at : 0]);
        }
        add(['replay', cutoff, +text.endsWith('\n'), fields.length, ...fields.flat()],
            oracle.playback(text, cutoff, fields.length));
    };
    const actors = ['all', 'user', 'agent'];
    const ranges = ['hour', 'day', 'week', 'month', 'all'];
    const byRange = (whos, ats, who, range, now) => {
        const rows = ats.map((at, index) => ({ index, id: String(index), who: actors[whos[index]], at }));
        const target = { who: actors[who], range: ranges[range] };
        add(['range', who, range, now, ...vec(ats), ...whos], oracle.remove(rows, target, now, false, false, false).indices);
    };
    const byId = (ids, wanted) => add(['ids', ...vec(ids.map(hex)), ...vec(wanted.map(hex))],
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
            const result = oracle.remove(ids.map(id => ({ id })), { ids }, 0, broken, rewrite, buffered);
            add(['outcome', +broken, selected, +rewrite, +buffered], [result.outcome]);
        }
    }

    for (let i = 0; i < trials; i++) {
        const chars = ['a', 'é', '한', '😀', '\0', '𐀀'];
        title(Array.from({ length: rand(360) }, () => chars[rand(chars.length)]).join(''));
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
            return ['{', meta, visit(id, rand(12)), update(id), { k: '?' }, 'null',
                    { ...visit(id), who: 3 }, update(id, 3), '[]'][rand(9)];
        });
        if (rand(4)) records.unshift(meta);
        replay(records, rand(4) !== 0);
    }

    write('cases.txt', cases.join('\n') + '\n');
    write('expected.json', JSON.stringify(expected));
    console.log(`${cases.length} cases prepared, ${kd} KD-1 inputs checked by scalar-prefix spec (seed ${seed})`);
}
