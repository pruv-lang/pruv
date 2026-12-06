import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const pinned = fs.readFileSync(path.join(copy, 'src/desktop/browser/agent-wait.ts'), 'utf8');
const lines = pinned.replaceAll('\r\n', '\n').split('\n');
const section = '// @source src/desktop/browser/agent-wait.ts 4-94\n';
assert.equal(excerpt.replaceAll('\r\n', '\n'), section + lines.slice(3, 94).join('\n') + '\n');

const RT = {
    selectorUnreadable: 'selectorUnreadable',
    staleRef: 'staleRef',
    waited: seconds => ['waited', seconds].join(':'),
    waitHidden: 'waitHidden',
    waitShown: 'waitShown',
    waitGone: 'waitGone',
    waitAppeared: 'waitAppeared',
    waitElementTimeout: (seconds, gone) => ['wet', seconds, gone].join(':'),
    waitTimeout: (seconds, gone) => ['wt', seconds, gone].join(':'),
};
let readClock;
const sandbox = vm.createContext({
    RT,
    engineText: entry => entry,
    Date: { now: () => readClock() },
    classify: async (check, forced) => forced === undefined ? check() : forced,
});
const source = excerpt.replace('export function createAgentWait', 'function createAgentWait')
    .replace('return { waitTab };', 'return { waitTab, check };')
    .replace('await check(call, tab, ctx, action)',
             'await classify(() => check(call, tab, ctx, action), deps.forced)');
vm.runInContext(stripTypeScriptTypes(source), sandbox);
const createAgentWait = sandbox.createAgentWait;
const limits = vm.runInContext('({wait_text_limit: WAIT_TEXT_LIMIT, wait_poll_ms: WAIT_POLL_MS})', sandbox);

const refused = { outcome: 'refused', body: RT.selectorUnreadable };
const stale = { outcome: 'stale', body: RT.staleRef };
const sleepStop = Symbol('poll');

function context() {
    let slept;
    const ctx = {
        language: 'en',
        async sleep(ms) {
            if (slept !== undefined) throw new Error('Unexpected second sleep');
            slept = ms;
            if (ms !== 1000) throw sleepStop;
        },
    };
    return { ctx, slept: () => slept };
}

function create({ evaluated, ref, got, forced }) {
    return createAgentWait({
        waitSeconds: () => 1,
        evalIso: evaluated,
        refEntry: () => ref,
        callOnRef: got,
        isAbort: () => false,
        pageResult: (_call, _tab, _ctx, outcome, body) => ({ outcome, body }),
        forced,
    });
}

function classification(result) {
    if (result === false) return 0;
    if (result === true) return 1;
    if (result === null) return 2;
    if (result.outcome === refused.outcome && result.body === refused.body) return 5;
    if (result.outcome === stale.outcome && result.body === stale.body) return 6;
    throw new Error('Unexpected check result ' + JSON.stringify(result));
}

async function valueCode(kind, value) {
    const action = [{ text: 'needle' }, { selector: '.target' }, { ref: 'r1' }][kind];
    const { check } = create({
        evaluated: async () => {
            if (kind === 1) return [false, true, 'bad', 42, null][value];
            if (value === 0) return 'page';
            if (value === 1) return 'page needle';
            if (value === 2) return null;
            if (value === 3) return 42;
            throw new Error('Read failed');
        },
        ref: value === 4 ? null : {},
        got: async () => {
            if (value === 3) throw new Error('Ref read failed');
            return [{ shown: false }, { shown: true }, null][value];
        },
    });
    return classification(await check({}, {}, context().ctx, action));
}

async function step(hasText, hasSelector, hasRef, gone, found, now, deadline) {
    const shift = Math.max(0, 1000 - deadline);
    let first = true;
    readClock = () => {
        if (!first) return now + shift;
        first = false;
        return deadline + shift - 1000;
    };
    const action = {
        text: hasText ? 'needle' : undefined,
        selector: hasSelector ? '.target' : undefined,
        ref: hasRef ? 'r1' : undefined,
        gone: Boolean(gone),
    };
    const selectorWins = !hasText && hasSelector;
    const refWins = !hasText && !hasSelector && hasRef;
    // Feed prebuilt objects at the ladder boundary when check cannot produce them
    // for the given condition flags. Codes 3 and 4 use the null path.
    const forced = found === 5 && !selectorWins ? refused :
                   found === 6 && !refWins ? stale : undefined;
    const { waitTab } = create({
        evaluated: async () => {
            if (found >= 2 && found <= 4) throw new Error('Read failed');
            if (hasText) return found === 1 ? 'needle' : '';
            return found === 5 ? 'bad' : found === 1;
        },
        ref: found === 6 ? null : {},
        got: async () => {
            if (found >= 2) throw new Error('Ref read failed');
            return { shown: found === 1 };
        },
        forced,
    });
    const { ctx, slept } = context();
    let result;
    try {
        result = await waitTab({}, {}, ctx, action);
    } catch (error) {
        if (error !== sleepStop) throw error;
        return 1000 + slept();
    }
    if (['refused', 'stale'].includes(result.outcome)) {
        assert.ok([5, 6].includes(classification(result)));
        return 1;
    }
    if (result.outcome === 'timeout') {
        if (result.body === RT.waitTimeout(1, action.gone)) return 6;
        if (result.body === RT.waitElementTimeout(1, action.gone)) return 7;
    }
    if (result.outcome === 'done') {
        if (result.body === RT.waited(1)) {
            assert.equal(slept(), 1000);
            return 10;
        }
        const done = [RT.waitAppeared, RT.waitGone, RT.waitShown, RT.waitHidden];
        const index = done.indexOf(result.body);
        if (index !== -1) return 2 + index;
    }
    throw new Error('Unexpected wait result ' + JSON.stringify(result));
}

async function textFound(body, needle) {
    const { check } = create({ evaluated: async () => body });
    // A boxed empty string enters the text arm and is converted to '' by includes.
    const result = await check({}, {}, context().ctx, { text: needle === '' ? Object(needle) : needle });
    assert.equal(typeof result, 'boolean');
    return Number(result);
}

const handlers = { wait_value_code: valueCode, wait_step: step, text_found: textFound };
const reached = new Map();
for (const [entry, ...args] of JSON.parse(fs.readFileSync(casesFile, 'utf8'))) {
    const result = Object.hasOwn(limits, entry) ? limits[entry] : await handlers[entry](...args);
    if (!reached.has(entry)) reached.set(entry, new Set());
    reached.get(entry).add(result);
    console.log(result);
}
for (const [entry, codes] of reached) {
    console.error(entry + ' codes ' + [...codes].sort((a, b) => a - b).join(','));
}
