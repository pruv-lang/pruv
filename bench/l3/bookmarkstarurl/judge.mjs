import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [blob, ...lanes] = process.argv.slice(2);
const source = readFileSync(blob, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const condition = "url.startsWith('http://') || url.startsWith('https://')";

function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}

function build(text) {
    return new vm.Script(`(() => { ${stripTypeScriptTypes(text)}\nreturn {setStarDeps, webUrl, paintStar, toggleBookmark}; })()`);
}

const original = build(source);
const substituted = build(replace(source, condition, 'portWebUrl(url)'));
const mutants = [
    ['case-folding', 'uppercase', build(replace(source, condition, condition.replaceAll('url.', 'url.toLowerCase().')))],
    ['short-prefix', 'colon', build(replace(source, condition, condition.replace('http://', 'http:')))],
    ['require-host', 'empty-authority', build(replace(source, condition, `(${condition}) && url.length > url.indexOf('://') + 3`))],
    ['omit-https', 'unicode', build(replace(source, condition, "url.startsWith('http://')"))],
    ['remove-paint-guard', 'uppercase', build(replace(source, ' && webUrl(url)', ''))],
    ['remove-toggle-guard', 'uppercase', build(replace(source, ' || !webUrl(tab.url)', ''))],
];

function classes() {
    const items = new Set();
    return {
        contains: name => items.has(name),
        toggle(name, enabled) { if (enabled) items.add(name); else items.delete(name); },
    };
}

const contexts = new WeakMap();

function withHost(script, host) {
    let context = contexts.get(script);
    if (!context) {
        context = vm.createContext(host);
        contexts.set(script, context);
    } else {
        Object.assign(context, host);
    }
    return script.runInContext(context);
}

async function trace(script, fixture, decision) {
    const events = [];
    const record = (name, ...args) => events.push([name, ...args]);
    const { url, available = true, existing = false, changeTab = false, missing = false } = fixture;
    const title = fixture.title ?? 'Example';
    const bookmark = { id: 'bookmark', url };
    let tab = missing ? undefined : { id: 'first-tab', url, title };
    let settle;
    const star = {
        hidden: true, disabled: false, title: '', innerHTML: '',
        classList: classes(),
        parentElement: { classList: classes() },
        setAttribute: (name, value) => record('attribute', name, value),
    };
    const ui = {
        key: 'project',
        star,
        bookmarks: {
            watch: key => record('watch', key),
            available: () => { record('available'); return available; },
            has: url => { record('has', url); return existing; },
            find: url => { record('find', url); return existing ? bookmark : undefined; },
            control: (payload, key) => {
                record('control', payload.action, payload.url, payload.title, key);
                return new Promise(resolve => { settle = resolve; });
            },
        },
        bubble: {
            update: () => record('update'),
            open: value => record('open', value.id, value.url),
        },
    };
    const { setStarDeps, webUrl, paintStar, toggleBookmark } = withHost(script, {
        portWebUrl: input => { assert.equal(input, url); return decision; },
        webChangeBlock: () => { record('view-check'); return fixture.viewOnly ? 'view-only' : ''; },
        t: key => key,
        icon: (name, size) => `${name}:${size}`,
        bookmarkReasonText: reason => reason,
        messageOf: String,
    });
    setStarDeps({
        panelUi: () => ui,
        currentTab: () => tab,
        bookmarkKey: tab => tab ? 'project' : '',
        toast: (...args) => record('toast', ...args),
    });
    const eligible = webUrl(url);
    paintStar(tab);
    const pending = toggleBookmark();
    if (settle) {
        if (changeTab) tab = { id: 'second-tab', url: 'https://other.test', title: 'Other' };
        settle({ ok: true, bookmark });
    }
    await pending;
    return {
        eligible, events, hidden: star.hidden, filled: star.classList.contains('is-on'),
        hasStar: star.parentElement.classList.contains('has-star'), disabled: star.disabled,
        title: star.title, icon: star.innerHTML,
    };
}

const fixed = [
    ...['http://', 'https://'].flatMap(prefix => Array.from({ length: prefix.length },
        (_, length) => ({ name: `short-${prefix}-${length}`, url: prefix.slice(0, length) }))),
    { name: 'uppercase', url: 'HTTP://x' },
    { name: 'uppercase-https', url: 'HTTPS://x' },
    { name: 'colon', url: 'http:' },
    { name: 'leading-space', url: ' http://x' },
    { name: 'backslash', url: String.raw`http:\\x` },
    { name: 'empty-authority', url: 'http://' },
    { name: 'empty-https-authority', url: 'https://' },
    { name: 'unicode', url: 'https://예시🙂' },
    { name: 'unavailable', url: 'https://example.test', available: false, existing: true },
    { name: 'existing', url: 'https://example.test', existing: true },
    { name: 'tab-changes', url: 'http://example.test', changeTab: true, title: 'Original title' },
    { name: 'view-only', url: 'https://example.test', viewOnly: true },
    { name: 'missing', url: '', missing: true },
];

const seed = 0xa1b00c47;
let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}

const prefixes = ['', 'http://', 'https://', 'HTTP://', 'http:', 'https:/', 'file://', ' https://', 'http:\\'];
const suffixes = ['', 'x', 'example.test', '界', '🙂', '/path?q=1', '\n', '\0', 'é'];
const seeded = Array.from({ length: 20_000 }, () => ({
    url: prefixes[random() % prefixes.length] + suffixes[random() % suffixes.length] +
        suffixes[random() % suffixes.length],
    available: (random() & 7) !== 0,
    existing: (random() & 3) === 0,
    changeTab: (random() & 1) !== 0,
    viewOnly: (random() & 7) === 0,
}));
const fixtures = [...fixed, ...seeded];
const traces = [];
for (const fixture of fixtures) traces.push(await trace(original, fixture));

const witnesses = new Map(fixed.map(({ name }, index) => [name, traces[index]]));
const calls = name => witnesses.get(name).events.filter(([call]) =>
    ['watch', 'has', 'find', 'control', 'open'].includes(call));
assert.deepEqual(calls('unavailable'), [['watch', 'project']]);
assert.deepEqual(calls('uppercase'), [['watch', 'project']]);
assert(witnesses.get('uppercase').hidden);
assert(witnesses.get('empty-authority').eligible);
assert(!witnesses.get('empty-authority').hidden);
assert(witnesses.get('existing').filled);
assert.deepEqual(calls('existing').map(([call]) => call), ['watch', 'has', 'find', 'open']);
assert.deepEqual(calls('tab-changes'), [
    ['watch', 'project'], ['has', 'http://example.test'], ['find', 'http://example.test'],
    ['control', 'add', 'http://example.test', 'Original title', 'project'],
]);

for (const [mutant, witness, script] of mutants) {
    const fixture = fixed.find(({ name }) => name === witness);
    assert.notDeepEqual(await trace(script, fixture), witnesses.get(witness), mutant);
    console.log('KILLED', mutant, witness);
}

const input = fixtures.map(({ url }) => Buffer.from(url).toString('hex') || '-').join('\n') + '\n';
for (const lane of lanes) {
    const run = spawnSync(lane, { input, encoding: 'utf8', maxBuffer: 2 ** 22 });
    assert.equal(run.status, 0, run.error ?? run.stderr);
    const decisions = run.stdout.trimEnd().split('\n');
    assert.equal(decisions.length, fixtures.length);
    for (const [index, fixture] of fixtures.entries()) {
        assert.match(decisions[index], /^[01]$/);
        assert.deepEqual(await trace(substituted, fixture, decisions[index] === '1'), traces[index],
            `${lane}: ${fixture.name ?? index}`);
    }
    console.log('PASS', lane, fixed.length, 'fixed +', seeded.length, 'seeded', `seed=0x${seed.toString(16)}`);
}
