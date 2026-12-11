import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { stripTypeScriptTypes } from 'node:module';

const [mode, lair, count, seed] = process.argv.slice(2);
const pin = 'fc7754176';
function source(file, sha) {
    const bytes = mode === 'copy' ? readFileSync(join(lair, file))
        : execFileSync('git', ['-C', lair, 'show', `${pin}:${file}`]);
    const actual = createHash('sha256').update(bytes).digest('hex');
    if (actual !== sha) throw Error(`${file}: expected SHA-256 ${sha}, got ${actual}`);
    return bytes.toString('utf8').split('\n');
}
const recovery = source('src/backend/requests/recovery-settings.ts', 'fffe4dffa5deb71cfbcf8561efa77019bec9d7b0d3186cfa3058180a86baa8ff');
source('src/shared/recovery-types.ts', '6bef61eb169404b6c91e73811e548e7f3141118b2b6a1c5de7ccf71af11f6eea');
const wire = source('src/shared/i18n/wire.ts', '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad');

const cut = (lines, first, last) => lines.slice(first - 1, last).join('\n');
const wireCut = cut(wire, 31, 34) + '\n' + cut(wire, 187, 195);
const patchCut = cut(recovery, 32, 52);
function load(body) {
    const js = stripTypeScriptTypes((wireCut + '\n' + body).replaceAll(/^export /gm, ''));
    // All cut calls supply the sentence. A call into localization escapes the boundary.
    return Function('wireKo', js + '\nreturn applyRecoveryPatch;')(() => { throw Error('unexpected wireKo'); });
}
const apply = load(patchCut);

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const text = s => `s${hex(s)}`;
const engines = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const limits = ['stop', 'wait', 'fallback'];
const notes = ['no-target', 'single-engine'];
const opt = (v, encode) => v === undefined ? '-' : encode(v);
const bool = b => +b;
const list = (xs, encode) => [xs.length, ...xs.flatMap(encode)].join(' ');
const target = x => [engines.indexOf(x.engine), text(x.model)];
const row = x => [...target(x), opt(x.account, text)];
const order = x => list(x, row);
const removals = x => list(x, target);
const own = (o, key) => Object.hasOwn(o, key);
const field = (o, key, encode) => own(o, key) ? (o[key] === undefined ? '?' : encode(o[key])) : '-';
function settings(s) {
    return [bool(s.autoResume), limits.indexOf(s.onLimit), bool(s.overloadFallback),
        field(s, 'startFallback', bool), field(s, 'chatAccountSwitch', bool),
        field(s, 'startFallbackNote', n => notes.indexOf(n)), order(s.order)].join(' ');
}
function patch(p) {
    return [field(p, 'autoResume', bool), field(p, 'onLimit', v => limits.indexOf(v)),
        field(p, 'overloadFallback', bool), field(p, 'startFallback', bool),
        field(p, 'chatAccountSwitch', bool), field(p, 'order', order),
        field(p, 'orderAdd', order), field(p, 'orderRemove', removals)].join(' ');
}
function outcome(fn, current, changes) {
    try {
        return 'ok ' + settings(fn(current, changes));
    } catch (e) {
        if (!own(e, 'i18n')) throw e;
        return ['err', text(e.message), text(e.i18n.key),
            field(e.i18n, 'args', args => text(JSON.stringify(args))),
            opt(e.code, text)].join(' ');
    }
}
function firstIndex(current, [gone]) {
    if (!gone) return '-';
    const found = (() => {
        try { return apply(current, { orderRemove: [gone] }); }
        catch (e) { if (!own(e, 'i18n')) throw e; return undefined; }
    })();
    if (!found) return '-';
    // Oracle filter keeps the object references of all surviving rows.
    return String(current.order.findIndex(step => !found.order.includes(step)));
}

const step = (engine, model, account) => ({ engine, model, ...(account === undefined ? {} : { account }) });
const a = step('codex', 'alpha', 'a');
const a2 = step('codex', 'alpha', 'b');
const aNoAccount = step('codex', 'alpha');
const b = step('claude', 'beta');
const c = step('grok', 'gamma');
const missing = step('kiro', 'missing');
const asTarget = ({ engine, model }) => ({ engine, model });
const current = (order, flags = {}) => ({ autoResume: true, onLimit: 'wait',
    overloadFallback: true, order, ...flags });
const fixed = [
    ['no-change', current([a], { startFallbackNote: 'single-engine' }), {}],
    ['empty-replacement', current([a]), { order: [] }],
    ['empty-replacement-empty-add', current([a]), { order: [], orderAdd: [] }],
    ['empty-replacement-empty-remove', current([a]), { order: [], orderRemove: [] }],
    ['empty-add', current([a]), { orderAdd: [] }],
    ['empty-remove', current([a]), { orderRemove: [] }],
    ['first-of-two', current([a, b, a, c]), { orderRemove: [asTarget(a)] }],
    ['absent-account-duplicates', current([aNoAccount, b, aNoAccount]), { orderRemove: [asTarget(a)] }],
    ['ambiguous-accounts', current([a, b, a2]), { orderRemove: [asTarget(a)] }],
    ['ambiguous-absent-account', current([aNoAccount, b, a]), { orderRemove: [asTarget(a)] }],
    ['ambiguous-empty-account', current([aNoAccount, step('codex', 'alpha', '')]), { orderRemove: [asTarget(a)] }],
    ['repeated-removals', current([a, b, a, c]), { orderRemove: [asTarget(a), asTarget(a)] }],
    ['late-missing', current([a, b]), { orderRemove: [asTarget(a), asTarget(missing)] }],
    ['remove-add', current([a, b]), { orderRemove: [asTarget(a)], orderAdd: [a2, c] }],
    ['false-overrides', current([a], { startFallback: true, chatAccountSwitch: true }),
        { autoResume: false, overloadFallback: false, startFallback: false, chatAccountSwitch: false, onLimit: 'stop' }],
    ['legacy-flags', current([]), { onLimit: 'fallback' }],
    ['fourth-row', current([a, b, c]), { orderAdd: [missing] }],
    ['replace-order', current([a, b]), { order: [c, a] }],
    ['unicode-model', current([step('cursor', '한글🙂', '계정'), b]), { orderRemove: [step('cursor', '한글🙂')] }],
];
let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const choices = [a, a2, aNoAccount, b, c, missing, step('cursor', '한글🙂', ''), step('qwen', '')];
const rows = n => Array.from({ length: pick(n) }, () => choices[pick(choices.length)]);
function random(i) {
    const s = current(rows(6), { autoResume: Boolean(pick(2)), onLimit: limits[pick(3)],
        overloadFallback: Boolean(pick(2)) });
    const p = {};
    for (const k of ['startFallback', 'chatAccountSwitch']) {
        if (pick(2)) s[k] = Boolean(pick(2));
        if (pick(2)) p[k] = Boolean(pick(2));
    }
    if (pick(2)) s.startFallbackNote = notes[pick(2)];
    if (pick(2)) p.autoResume = Boolean(pick(2));
    if (pick(2)) p.overloadFallback = Boolean(pick(2));
    if (pick(2)) p.onLimit = limits[pick(3)];
    if (!pick(5)) p.order = rows(5);
    if (!pick(3)) p.orderAdd = rows(5);
    if (!pick(3)) p.orderRemove = rows(5).map(asTarget);
    return [`seed-${i}`, s, p];
}

const mutants = [
    ['empty-arrays-absent', 'empty-replacement-empty-add', 'patch.order && (patch.orderAdd || patch.orderRemove)',
        'patch.order?.length && (patch.orderAdd?.length || patch.orderRemove?.length)'],
    ['remove-all', 'first-of-two', 'index !== at', '!hits.includes(order[index]!)'],
    ['remove-last', 'first-of-two', 'order.indexOf(hits[0]!)', 'order.indexOf(hits[hits.length - 1]!)'],
    ['pick-ambiguous-account', 'ambiguous-absent-account', ' || hits.some(step => step.account !== hits[0]!.account)', ''],
    ['prepend-additions', 'remove-add', '[...order, ...patch.orderAdd]', '[...patch.orderAdd, ...order]'],
    ['validate-cap', 'fourth-row', 'if (patch.orderAdd) order = [...order, ...patch.orderAdd];',
        'if (patch.orderAdd) order = [...order, ...patch.orderAdd]; if (order.length > 3) throw lineProblem();'],
    ['mutate-before-rejection', 'late-missing', 'order = order.filter((_, index) => index !== at);',
        'order.splice(at, 1);'],
    ['false-is-missing', 'false-overrides', 'patch.autoResume ?? current.autoResume', 'patch.autoResume || current.autoResume'],
];

function observation(fn, s, p) {
    const result = outcome(fn, s, p);
    return [result, settings(s), patch(p)].join('\t');
}
const kills = mutants.map(([name, label, before, after]) => {
    if (patchCut.split(before).length !== 2) throw Error(`non-unique mutation: ${name}`);
    const [, s, p] = fixed.find(case_ => case_[0] === label);
    // Keep independent object identity for the mutation control.
    const copy = o => JSON.parse(JSON.stringify(o));
    const baseline = observation(apply, copy(s), copy(p));
    const mutated = observation(load(patchCut.replace(before, after)), copy(s), copy(p));
    if (baseline === mutated) throw Error(`surviving mutant: ${name}`);
    return [name, label];
});
const cases = [...fixed, ...Array.from({ length: Number(count) }, (_, i) => random(i))].map(([label, s, p]) => {
    // Repeated equal rows in typed JSON are distinct objects, as at the request boundary.
    s = JSON.parse(JSON.stringify(s));
    p = JSON.parse(JSON.stringify(p));
    const input = settings(s) + ' ' + patch(p);
    const helper = firstIndex(s, p.orderRemove ?? []);
    return { label, input, helper, has_removal: (p.orderRemove?.length ?? 0) > 0, expected: observation(apply, s, p) };
});
console.log(JSON.stringify({ cases, kills, fixed: fixed.length }));
