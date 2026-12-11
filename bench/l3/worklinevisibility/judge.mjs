import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [blob, ...runners] = process.argv.slice(2);
const source = readFileSync(blob, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const hidden = '!progress || progress === statusText';
const clipped = 'live.scrollWidth > live.clientWidth';
const restore = "if (full && clipped) container.classList.add('is-full');";

function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}

const build = text => new vm.Script(stripTypeScriptTypes(text) + '\nsyncWorkLine');
const original = build(source);
const substituted = build(replace(replace(source, hidden, 'progressHidden(progress, statusText)'),
    clipped, 'progressClipped(live.scrollWidth, live.clientWidth)'));
const mutants = [
    ['prefix-equality', 'prefix-equality', build(replace(source, hidden, '!progress || progress.startsWith(statusText)'))],
    ['clipping-equality', 'unicode', build(replace(source, clipped, 'live.scrollWidth >= live.clientWidth'))],
    ['measure-expanded', 'stream-append', build(replace(source,
        `if (full) container.classList.remove('is-full');\n  const clipped = ${clipped};`,
        `const clipped = ${clipped};\n  if (full) container.classList.remove('is-full');`))],
    ['restore-fitting-full', 'expanded-now-fits', build(replace(source, restore, "if (full) container.classList.add('is-full');"))],
];

function element() {
    const classes = new Set();
    const attrs = new Map();
    return {
        isConnected: true,
        dataset: {},
        title: '',
        classList: {
            contains: name => classes.has(name),
            add: (...names) => names.forEach(name => classes.add(name)),
            remove: (...names) => names.forEach(name => classes.delete(name)),
            toggle(name, value) { if (value) classes.add(name); else classes.delete(name); },
        },
        setAttribute: (name, value) => attrs.set(name, String(value)),
        removeAttribute: name => attrs.delete(name),
        getAttribute: name => attrs.get(name) ?? null,
        set tabIndex(value) { attrs.set('tabindex', String(value)); },
    };
}

const prefix = 'a'.repeat(512);
const sequence = [
    { name: 'empty', text: '', status: '' },
    { name: 'trimmed-equal', text: ' same\t', status: ' same ' },
    { name: 'attention', text: 'live', status: 'Wait', attention: true },
    { name: 'prefix-equality', text: 'same tail', status: 'same', width: 99 },
    { name: 'long-prefix', text: prefix + 'A', status: prefix + 'B', width: 101 },
    { name: 'unicode', text: 'e\u0301', status: 'é', width: 100 },
    { name: 'stream', text: 'answer', status: 'Working', width: 101 },
    { name: 'stream-append', text: 'answer plus', status: 'Working', width: 101, expand: true },
    { name: 'expanded-now-fits', text: 'answer plus more', status: 'Working', width: 100 },
    { name: 'stream-reclip', text: 'answer plus more text', status: 'Working', width: 101 },
    { name: 'replacement', text: 'replacement', status: 'Working', width: 101, expand: true },
    { name: 'queue-one', text: 'replacement!', status: 'Working', width: 101, hold: true },
    { name: 'queue-two', text: 'replacement!!', status: 'Working', width: 99 },
    { name: 'hidden-again', text: '', status: 'Working' },
];

function trace(script, decisions = {}, steps = sequence) {
    const line = element(), container = element(), live = element(), status = element();
    const frames = [];
    const reads = [];
    let width;
    live.parentElement = container;
    line.closest = selector => {
        assert.equal(selector, '.work-group');
        return { querySelector: ref => {
            assert.equal(ref, '[data-role="live"]');
            return live;
        } };
    };
    line.querySelector = ref => {
        assert.equal(ref, '[data-role="work-status"]');
        return status;
    };
    const full = () => container.classList.contains('is-full');
    Object.defineProperties(live, {
        scrollWidth: { get() {
            const measured = full() ? 100 : width;
            reads.push(['scrollWidth', full(), measured]);
            return measured;
        } },
        clientWidth: { get() {
            reads.push(['clientWidth', full(), 100]);
            return 100;
        } },
    });
    const sync = script.runInNewContext({
        ...decisions, requestAnimationFrame: frame => frames.push(frame),
    });
    const snapshot = () => ({
        liveHidden: live.classList.contains('hidden'),
        statusHidden: status.classList.contains('hidden'),
        title: line.title,
        measuredText: container.dataset.measuredText,
        queued: frames.length,
        full: full(),
        clipped: container.classList.contains('is-clipped'),
        role: container.getAttribute('role'),
        tabIndex: container.getAttribute('tabindex'),
        expanded: container.getAttribute('aria-expanded'),
    });
    return steps.map(step => {
        width = step.width ?? 100;
        live.textContent = step.text;
        status.textContent = step.status;
        line.classList.toggle('is-attention', Boolean(step.attention));
        if (step.expand) {
            assert.ok(container.classList.contains('is-clipped'));
            container.classList.add('is-full');
            container.setAttribute('aria-expanded', 'true');
        }
        reads.length = 0;
        sync(line);
        const before = snapshot();
        if (!step.hold) {
            while (frames.length) frames.shift()();
        }
        return { name: step.name, before, after: snapshot(), reads: reads.slice() };
    });
}

const fixed = trace(original);
const byName = name => fixed.find(row => row.name === name);
assert.deepEqual(byName('empty').after, {
    liveHidden: true, statusHidden: true, title: '', measuredText: '', queued: 0,
    full: false, clipped: false, role: null, tabIndex: null, expanded: null,
});
assert.equal(byName('trimmed-equal').after.title, 'same same');
assert.equal(byName('trimmed-equal').after.liveHidden, true);
assert.equal(byName('attention').after.title, 'Wait');
assert.equal(byName('attention').after.liveHidden, true);
assert.equal(byName('prefix-equality').after.liveHidden, false);
assert.equal(byName('prefix-equality').after.clipped, false);
assert.equal(byName('long-prefix').after.clipped, true);
assert.equal(byName('unicode').after.liveHidden, false);
assert.equal(byName('unicode').after.clipped, false);
assert.deepEqual(byName('stream-append').reads, [['scrollWidth', false, 101], ['clientWidth', false, 100]]);
assert.deepEqual(byName('stream-append').after, {
    liveHidden: false, statusHidden: false, title: 'Working answer plus', measuredText: 'answer plus',
    queued: 0, full: true, clipped: true, role: 'button', tabIndex: '0', expanded: 'true',
});
assert.deepEqual(byName('expanded-now-fits').after, {
    liveHidden: false, statusHidden: false, title: 'Working answer plus more',
    measuredText: 'answer plus more', queued: 0, full: false, clipped: false,
    role: null, tabIndex: null, expanded: null,
});
assert.equal(byName('replacement').before.full, false);
assert.equal(byName('queue-one').after.queued, 1);
assert.equal(byName('queue-two').before.queued, 1);
for (const [mutant, witness, script] of mutants) {
    const end = sequence.findIndex(step => step.name === witness) + 1;
    const actual = trace(script, {}, sequence.slice(0, end));
    assert.notDeepEqual(actual.at(-1), fixed[end - 1], mutant);
    console.log('KILLED', mutant, witness);
}

const evaluate = new vm.Script(`
    [(progress, statusText) => ${hidden}, (live) => ${clipped}]
`).runInNewContext();
const seed = 0xa1f71eaa;
let random = seed;
function next() {
    random = (Math.imul(random, 1664525) + 1013904223) >>> 0;
    return random >>> 8;
}
const key = (...args) => JSON.stringify(args);
const fixedRows = sequence.map(({ text, status, attention, width }) =>
    [attention ? '' : text.trim(), status.trim(), width ?? 100, 100]);
const rows = [...fixedRows, ['\0', '', 0, 0], ['🙂', '🙂', 2147483647, 0]];
for (let i = 0; i < 20_000; i++) {
    const length = next() % 128;
    const prefix = ['z', 'é', '字', '🙂', '\0'][next() % 5].repeat(length);
    const status = prefix + 'A';
    const progress = ['', status, prefix + 'B', status + 'more', prefix][next() % 5];
    const client = next() % 16_384 + 1;
    rows.push([progress, status, client + (next() % 3) - 1, client]);
}
const encode = text => Buffer.from(text).toString('hex') || '-';
const input = rows.map(([progress, status, scroll, client]) =>
    `${encode(progress)} ${encode(status)} ${scroll} ${client}`).join('\n') + '\n';
const expected = rows.map(([progress, status, scrollWidth, clientWidth]) =>
    `${+evaluate[0](progress, status)} ${+evaluate[1]({ scrollWidth, clientWidth })}`);

for (const runner of runners) {
    const result = spawnSync(runner, { input, encoding: 'utf8', maxBuffer: 2 ** 22 });
    assert.equal(result.status, 0, result.error?.message ?? result.stderr);
    const outputs = result.stdout.trimEnd().split('\n');
    assert.equal(outputs.length, rows.length);
    for (let i = 0; i < outputs.length; i++) assert.equal(outputs[i], expected[i], `scalar row ${i}`);
    const text = new Map(), widths = new Map();
    for (let i = 0; i < fixedRows.length; i++) {
        const [progress, status, scroll, client] = rows[i];
        text.set(key(progress, status), outputs[i][0]);
        widths.set(key(scroll, client), outputs[i][2]);
    }
    const readDecision = (map, a, b) => {
        const decision = map.get(key(a, b));
        assert.notEqual(decision, undefined);
        return decision === '1';
    };
    const decisions = {
        progressHidden: (a, b) => readDecision(text, a, b),
        progressClipped: (a, b) => readDecision(widths, a, b),
    };
    assert.deepEqual(trace(substituted, decisions), fixed);
    console.log('PASS', runner, 'fixed snapshots', sequence.length, 'fixed scalar rows', fixedRows.length + 2,
        'seeded scalar rows', 20_000, 'seed', seed.toString(16));
}
