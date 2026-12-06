import assert from 'node:assert/strict';
import fs from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [excerpt, fixtures] = process.argv.slice(2);
const source = fs.readFileSync(excerpt, 'utf8');
assert.deepEqual(source.split('\n'),
    fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').split('\n'));
const state = ['checking', 'ready', 'missing', 'unsupported-version', 'login-required', 'usage-limit', 'unknown'];
const status = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const kinds = ['resume', 'limit-wait', 'fallback', 'overload', 'account'];
const engine = 'codex';
let clock, delays, cleared, repaintCalls;
const app = {};
const busy = new Set();
const context = vm.createContext({
    app, busy, t: (key, params) => ({key, params}),
    accountsOf: id => app.snapshot.engines[id]?.accounts ?? [],
    limitBlocksPicked: (_engine, info) => info.limits?.blocks ?? false,
    isLimitedNow: info => info.limits?.limited ?? false,
    nextLimitChangeAt: info => info.limits?.next,
    copiedTurn: turn => turn.copied,
    Date: {now: () => clock},
    setTimeout: (callback, delay) => {
        delays.push({callback, delay});
        return delays.length;
    },
    clearTimeout: timer => cleared.push(timer),
    scheduleRender: () => {},
    node: (tag, className, text) => ({
        tag, className, text, disabled: false, setAttribute() {}, addEventListener() {},
    }),
    targetLabel: (id, model) => `${id}/${model}`,
    accountLabel: (id, account) => `${id}/${account}`,
    engineIdOf: id => id ?? engine,
    formatAt: time => String(time),
    AUTO_CONTINUE_MAX: 3,
    recordRepaint: () => repaintCalls++,
});
const js = stripTypeScriptTypes(source.replace(/^export /gm, ''));
const api = vm.runInContext(js + `
const schedule = scheduleLimitRepaint;
scheduleLimitRepaint = choices => { recordRepaint(); schedule(choices); };
({
    stateText, unusable, defaultIsMetered, otherAccounts, accountKeyOf,
    scheduleLimitRepaint, armLimitRepaint, turnLimitResetsAt, recoveryKey,
    recoveryCard, recoveryBubbleText, cap: REPAINT_TIMES_MAX,
    reset() { repaintTimes.clear(); repaintTimer = undefined; repaintAt = undefined; },
    seed(times, armed) {
        for (const time of times) repaintTimes.add(time);
        if (armed !== null) { repaintAt = armed; repaintTimer = 99; }
    },
    times() { return [...repaintTimes]; },
})
`, context);

function setup(accounts = [], info = {}, creditUse = false) {
    app.snapshot = {engines: {[engine]: {...info, accounts}},
        engineLogins: {[engine]: {creditUse}}};
}

function choice(id, index, code = 1, metered = false, creditUse = false, blocks = false) {
    return {id, name: String(index), state: state[code], provider: metered ? 'provider' : undefined,
        creditUse, limits: {blocks}, limitResetsAt: String(index)};
}

function card(isLast, hasPending, kind, hasEnd, code, persistenceError, copied, temporary,
              runAs, running, usageLimit, blocked) {
    const turn = {id: 'turn', status: status[code], persistenceError, copied,
        recoveryEnd: hasEnd ? 'end' : undefined, failure: usageLimit ? 'usage-limit' : undefined};
    const turns = [...running, turn];
    if (!isLast) turns.push({id: 'later', status: 'completed'});
    const recovery = {turnId: hasPending ? turn.id : 'unrelated', kind: kinds[kind],
        dueAt: 5, next: {resumes: 2, to: {engine, model: 'sample'}}};
    return api.recoveryCard({id: 'session', turns, recovery, temporary, runAs}, turn, engine, blocked);
}

function plan(result) {
    const lines = ['recovery.card.resume', 'recovery.card.limitWait',
        'recovery.card.handoff', 'recovery.end.end'];
    for (const note of result.notes) {
        assert.equal(note.tag, 'p');
        assert.equal(note.className, 'rc-note rc-recovery');
        assert.ok(lines.includes(note.text.key) || note.text.key === 'recovery.card.noAccount');
    }
    for (const action of result.actions) {
        assert.equal(action.tag, 'button');
        assert.equal(action.className, 'btn btn-ghost');
        assert.ok(['now', 'cancel', 'otherAccount'].some(name => action.text.key === 'recovery.action.' + name));
    }
    const note = result.notes.find(n => lines.includes(n.text.key));
    const action = name => result.actions.find(a => a.text.key === 'recovery.action.' + name);
    const now = action('now'), cancel = action('cancel'), other = action('otherAccount');
    assert.equal(Boolean(now), Boolean(cancel));
    return [note ? lines.indexOf(note.text.key) + 1 : 0, +!!now, +!!now?.disabled,
        +!!cancel?.disabled, +result.notes.some(n => n.text.key === 'recovery.card.noAccount'),
        +!!other, +!!other?.disabled, +(repaintCalls > 0)];
}

function judge([op, ...args]) {
    api.reset();
    setup();
    busy.clear();
    clock = 0;
    delays = [];
    cleared = [];
    repaintCalls = 0;
    switch (op) {
    case 'state': {
        const [limited, blocks, code] = args;
        const result = api.stateText({state: state[code], info: {limits: {limited, blocks}}});
        const index = ['usageLimit', 'usesCredits', 'ready', 'loginRequired', 'other']
            .indexOf(result.key.replace('recovery.state.', ''));
        assert.ok(index >= 0);
        return index;
    }
    case 'unusable':
        return +api.unusable({state: state[args[1]], info: {limits: {blocks: args[0]}}});
    case 'metered':
        setup([], {account: args[0] ? {kind: [null, 'api-key', 'bedrock', 'oauth'][args[0]]} : undefined});
        return +api.defaultIsMetered(engine);
    case 'accounts': {
        const [ids, mode, current] = args;
        setup(ids.map((id, i) => choice(id, i + 1)));
        return api.otherAccounts(engine, [undefined, null, current][mode])
            .map(item => item.id === null ? 0 : Number(item.name));
    }
    case 'verdict': {
        const [keep, metered, states, blocks] = args;
        const accounts = keep.map(i => choice('id' + i, i, states[i], metered[i], false, blocks[i]));
        setup(accounts);
        const p = plan(card(true, false, 0, false, 4, false, false, false, false, [], true, false));
        return p[4] ? 1 : p[5] ? 2 : 0;
    }
    case 'keys': {
        const [states, metered, credit, blocks] = args;
        const first = choice(null, 0, states[0], metered[0], credit[0], blocks[0]);
        setup(states.slice(1).map((s, i) => choice('id' + i, i + 1, s,
            metered[i + 1], credit[i + 1], blocks[i + 1])),
            {...first, account: {kind: first.provider ? 'api-key' : 'oauth'}}, first.creditUse);
        return api.accountKeyOf(engine).map(([, , s, m, c, , b]) => state.indexOf(s) * 8 + m * 4 + c * 2 + +b);
    }
    case 'max':
        return api.cap;
    case 'repaint': {
        const [times, now, blocks, next] = args;
        clock = now;
        api.seed(times, null);
        api.scheduleLimitRepaint(next.map((at, i) => ({info: {limits: {
            blocks: blocks[i], next: at <= now ? undefined : at,
        }}})));
        return api.times().sort((a, b) => a - b);
    }
    case 'timer': {
        const [times, now, armed, at] = args;
        clock = now;
        api.seed(times, armed ? at : null);
        api.armLimitRepaint(now);
        assert.equal(cleared.length, +Boolean(armed && delays.length));
        return delays[0]?.delay ?? -1;
    }
    case 'reset': {
        const [limited, ids, id] = args;
        setup(ids.map((name, i) => choice(name, i)), {limitResetsAt: '-1'});
        return Number(api.turnLimitResetsAt({failure: limited ? 'usage-limit' : undefined,
            execution: {engine, account: id ? {id} : undefined}}) ?? -2);
    }
    case 'recovery': {
        const [failed, limited, last] = args;
        setup([], {state: 'ready', limitResetsAt: 'reset'});
        const turn = {id: 'turn', status: failed ? 'failed' : 'completed',
            failure: limited ? 'usage-limit' : undefined};
        const key = api.recoveryKey({turns: last ? [turn] : [], recovery: {}}, turn);
        if (key === null) return -1;
        const bits = +!!key[0] + 2 * !!key[1] + 4 * !!key[2];
        assert.notEqual(bits, 0);
        return bits;
    }
    case 'running': {
        const [statuses] = args;
        // A failed final turn with a usable alternative repaints iff no turn is running.
        setup([choice('alternative', 1)]);
        card(true, false, 0, false, 4, false, false, false, false,
            statuses.map(code => ({status: status[code]})), true, false);
        return +(repaintCalls === 0);
    }
    case 'card': {
        const [last, pending, kind, end, code, error, copied, temp, runAs, running,
            limited, verdict, blocked, now, cancel, account] = args;
        setup(verdict ? [choice('alternative', 1, verdict === 1 ? 4 : 1)] : []);
        for (const [on, name] of [[now, 'now'], [cancel, 'cancel'], [account, 'account']])
            if (on) busy.add(name + ':turn');
        return plan(card(last, pending, kind, end, code, error, copied, temp, runAs,
            running ? [{status: 'running'}] : [], limited, blocked));
    }
    case 'bubble': {
        const [auto, recovery, kind] = args;
        const bubble = api.recoveryBubbleText({autoContinue: auto ? {round: 1} : undefined,
            recovery: recovery ? {kind: kinds[kind], resumes: 1} : undefined});
        if (bubble === null) return -1;
        const code = ['autoContinue', 'resume', 'limitWait', 'fallback',
            'overload', 'account'].indexOf(bubble.key.replace('recovery.bubble.', ''));
        assert.ok(code >= 0);
        return code;
    }
    default: throw new Error(op);
    }
}
const cases = JSON.parse(fs.readFileSync(fixtures, 'utf8'));
console.log(JSON.stringify(cases.map(item => String(judge(item)))));
