import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, seed, count] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(file, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const hex = s => 'x' + Buffer.from(s).toString('hex');
const phases = ['queued', 'reading', 'done', 'partial', 'failed', 'unsupported'];
const kinds = ['pdf', 'docx', 'xlsx', 'csv', 'text', 'image', 'unknown', 'unsupported'];
const image = 'wireDocs.note.imageBlurry';
const pdf = 'wireDocs.note.pdfBlurry';
const noText = 'wireDocs.reason.noReadableText';
const wire = key => ({ key });
const flag = x => x ? 1 : 0;
const pair = xs => xs === undefined ? [0, 0] : [1, xs.length, ...xs.map(x => hex(x?.key ?? ''))];
const list = xs => [xs.length, ...xs.map(hex)];
let emitted = 0;
const emit = (kind, input, expected) => { emitted++; console.log(JSON.stringify([kind, [kind, ...input].join(' '), hex(expected)])); };

function doc(patch) {
    const s = { state: 'done', kind: 'pdf', notes: [], missing: [], ...patch };
    const p = s.progress;
    const o = s.ocr;
    const text = oracle.docStateText(s);
    const chip = oracle.docChipText(s);
    emit('doc', [
        phases.indexOf(s.state), kinds.indexOf(s.kind), s.pages ?? 0, s.blocks ?? 0,
        s.sheets?.length ?? 0, s.lines ?? 0, o?.blurry ?? 0, p?.done ?? 0, p?.total ?? 0,
        hex(p?.unit ?? ''), hex(p?.unitI18n?.key ?? ''), flag(o), o?.units ?? 0,
        o?.confidence ?? 0, hex(s.reason ?? ''), hex(s.reasonI18n?.key ?? ''),
        ...list(s.missing), ...pair(s.missingI18n), ...list(s.notes), ...pair(s.notesI18n),
    ], [text.tone, text.text, chip.tone, chip.text, oracle.docStateTitle(s)].join('\n'));
}

for (const state of phases) for (const kind of kinds) {
    for (let mask = 0; mask < 16; mask++) {
        doc({ state, kind, pages: mask & 1 ? 3 : 0, blocks: mask & 2 ? 17 : 0,
            sheets: mask & 4 ? ['첫째', '둘째'] : [], lines: mask & 8 ? 40000 : 0 });
    }
    for (const notesI18n of [undefined, [], [wire(image)], [wire(pdf)], [null], [wire(image), null]]) {
        for (const ocr of [undefined, { units: 0, confidence: 0, blurry: 0 },
            { units: 3, confidence: 89.5, blurry: 0 }, { units: 3, confidence: 99.5, blurry: 2 }]) {
            doc({ state, kind, notes: ['원문🙂'], notesI18n, ocr });
        }
    }
}

for (const [done, total] of [[0, 0], [9, 0], [0, 1], [3, 5], [1048576, 1048576]]) {
    for (const unitI18n of [undefined, wire('unit.pages')]) {
        doc({ state: 'reading', progress: { done, total, unit: '쪽🙂', unitI18n } });
    }
}
for (const confidence of [0, 0.49999999999999994, 0.5, 0.5000000000000001, 1.5, 99.49999999999999, 99.5, 100]) {
    doc({ kind: 'image', ocr: { units: 1, confidence, blurry: 1 },
        reason: '이유', reasonI18n: wire('reason.key'), missing: ['1', '3–5'],
        missingI18n: [null, wire('range.key')], notes: ['raw', 'img', 'pdf'],
        notesI18n: [null, wire(image), wire(pdf)] });
}
doc({ reason: '', reasonI18n: wire('ignored'), missing: ['a', 'b'], missingI18n: [wire('ignored')] });

for (const [i, kind] of kinds.entries()) emit('label', [i], oracle.docKindLabel(kind));
for (const reason of [undefined, '', 'changed', 'x', 'Changed', 'changed\0', '한글🙂', 'x'.repeat(1048576)]) {
    for (const i18n of [undefined, wire('reason.key')]) {
        emit('fail', [hex(reason ?? ''), hex(i18n?.key ?? '')], oracle.failReason(reason, i18n));
    }
}
for (const i of new Set([...Array.from({ length: 2001 }, (_, i) => i),
    26, 27, 52, 53, 676, 677, 702, 703, 18278, 18279, 475254, 475255, 1000000])) {
    emit('col', [i], oracle.colName(i));
}

// Fixed cases (LMAPWXWY-T1): the no-readable-text reason, notes lists and rounding boundaries.
const before = emitted;
const reasons = [undefined, wire(noText), wire('wireDocs.reason.other'), wire(noText + 'X'), wire(noText.slice(0, -1)), {}];
for (const state of phases) for (const kind of ['pdf', 'image']) for (const reasonI18n of reasons) {
    for (const reason of [undefined, 'raw reason']) doc({ state, kind, pages: 2, reason, reasonI18n });
}
for (const state of ['done', 'partial']) for (const kind of ['pdf', 'image']) {
    doc({ state, kind, notes: [], notesI18n: [] });
    doc({ state, kind, notes: [] });
    doc({ state, kind, notes: ['a'] });
    doc({ state, kind, notes: ['a'], notesI18n: [wire(image)] });
    doc({ state, kind, notes: ['a'], notesI18n: [wire(pdf)] });
}
for (const confidence of [0, 0.5, 99.5, 100]) doc({ ocr: { units: 1, confidence, blurry: 0 } });
console.error('fixed reason / notes / rounding cases: ' + (emitted - before));

let rng = Number(seed) >>> 0;
function pick(n) {
    rng = (Math.imul(1664525, rng) + 1013904223) >>> 0;
    return Math.floor(rng * n / 4294967296);
}
for (let i = 0; i < Number(count); i++) {
    const notes = Array.from({ length: pick(5) }, (_, j) => '메모\n' + j);
    const keys = [null, wire(image), wire(pdf), wire('wireDocs.note.imageBlurryX')];
    const paired = Array.from({ length: pick(3) ? notes.length : pick(5) }, () => keys[pick(keys.length)]);
    doc({ state: phases[pick(phases.length)], kind: kinds[pick(kinds.length)],
        notes, notesI18n: pick(2) ? paired : undefined,
        reasonI18n: reasons[pick(reasons.length)],
        reason: pick(2) ? 'a|b\0' : '', missing: pick(2) ? ['1, 2'] : [],
        progress: pick(2) ? { done: pick(11), total: pick(11), unit: '개' } : undefined,
        pages: pick(2) ? pick(101) : undefined, blocks: pick(2) ? pick(101) : undefined,
        lines: pick(2) ? pick(101) : undefined, sheets: pick(2) ? ['s'] : undefined,
        ocr: pick(2) ? { units: pick(6), confidence: pick(401) / 4, blurry: pick(3) } : undefined });
    const index = pick(1000001);
    emit('col', [index], oracle.colName(index));
}
