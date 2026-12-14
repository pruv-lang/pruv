const sessionId = 'a1234567-89aB-cDeF-0123-456789ABCDEF';
const tagId = '00000000-1111-2222-3333-444444444444';
const name = '\ufeff 한글 🐋\u3000';
const color = '#AbC123';
const kinds = ['create-tag', 'update-tag', 'delete-tag', 'set-session-tag'];
const good = [{name, color, sessionId}, {tagId, name, color}, {tagId}, {sessionId, tagId}];
const bad = [null, false, true, 0, -2.25, {}, [1], {name, nested: [null, {tagId}]}];
const chars = (a, b) => Array.from({length: b-a+1}, (_, i) => String.fromCodePoint(a+i));
const controls = [...chars(0, 31), ...chars(127, 159), '\u2028', '\u2029'];
const spaces = [' ', '\xa0', '\u1680', ...chars(0x2000, 0x200a), '\u202f', '\u205f', '\u3000', '\ufeff'];
const palette = 'red orange amber yellow lime green emerald teal sky blue indigo violet purple pink brown gray'.split(' ');
// Original 12-color tag requests, including all nine legacy colors.
const old = 'sand moss slate lavender rose teal stone clay olive sky indigo plum'.split(' ');

function* names() {
    yield* ['', 'a', '가', '😀', 'a b', 'e\u0301', '👩‍💻', '\u200b', '\u180e', '\ufffd',
        spaces.join(''), '가'.repeat(65536), ' '.repeat(50001)+'a'+' '.repeat(50001)];
    for (const c of [...controls, ...spaces]) yield* [c, c+'X', 'X'+c, 'X'+c+'Y', c+name+c];
    for (let n = 22; n <= 26; n++) {
        for (const x of ['a'.repeat(n), '한'.repeat(n), '😀'.repeat(n>>1)+'글'.repeat(n%2),
            '가'.repeat(n-2)+'😺']) yield* [x, '\ufeff '+x+'\u3000'];
    }
}

function* ids() {
    yield* ['', tagId, sessionId, sessionId.toUpperCase(), sessionId.toLowerCase(),
        'a'.repeat(36), sessionId+'\n', ' '+sessionId, '한'.repeat(36), 'a'.repeat(65536)];
    for (let i = 0; i < 36; i++) {
        for (const x of ['', 'a', '0', 'F', 'g', '-', '_', '９', '\n', 'aa']) {
            yield sessionId.slice(0, i)+x+sessionId.slice(i+1);
        }
    }
}

function* colors() {
    yield* [...palette, ...old, ...palette.map(x => x.toUpperCase()), '', 'grey', ' red',
        'blue ', '#abc', '#ABC', '#1234', '#12345', '#1234567', '#12345678', '#FFFFFF',
        '#000000', '#abcdef', color, 'abcdef', '#abcdef\n', '💙', 'a'.repeat(65536)];
    for (let i = 0; i < 7; i++) {
        for (const c of [...chars(0, 127), '가', '５']) yield color.slice(0,i)+c+color.slice(i+1);
    }
}

function* inputs(op) {
    const full = good[op];
    yield* [full, ...bad, '', '한글', [], {kind:'other', ...full}, {...full, ignored:bad},
        {kind:kinds[op], ...full, extra: {name:null, values:bad}}];
    // Cartesian field shapes. Omitted fields really disappear before decoding.
    function* vary(keys, r) {
        if (!keys.length) { yield r; return; }
        const [key, ...rest] = keys;
        yield* vary(rest, r);
        for (const v of [full[key], '', ...bad]) yield* vary(rest, {...r, [key]:v});
    }
    yield* vary(Object.keys(full), {});
    for (const id of ids()) {
        if ('tagId' in full) yield {...full, tagId:id};
        if ('sessionId' in full) yield {...full, sessionId:id};
    }
    if (op < 2) {
        for (const n of names()) {
            yield {...full, name:n};
            yield {...full, name:n, color:'#rgb'};
        }
        for (const c of colors()) {
            yield {...full, color:c};
            yield op === 0 ? {name, color:c} : {tagId, color:c};
        }
    }
}

export function* cases() {
    for (const [op, kind] of kinds.entries()) {
        for (const input of inputs(op)) yield [op, kind, JSON.parse(JSON.stringify(input))];
    }
}
