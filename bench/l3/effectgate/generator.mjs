export const numeric = ['on', 'seconds', 'timeoutSeconds', 'exitCode', 'idleSeconds',
    'retryMax', 'retryDelaySeconds', 'aiDailyMax', 'depth', 'maxDepth', 'maxPerRoot', 'maxPerHour', 'rootDepth'];
export const keys = [...numeric, 'action', 'repeatKind', 'limit', 'hasPrecheck'];
const choices = {
    action: ['pause', 'resume', 'run', 'delete', 'seen'],
    repeatKind: ['every', 'once', 'daily', 'weekdays', 'weekly', 'hourly', 'github'],
    limit: ['depth', 'root', 'hour'],
};
const full = {
    ...Object.fromEntries(numeric.map((key, i) => [key, i === 0 ? false : i - 3.5])),
    action: 'pause', repeatKind: 'weekly', limit: 'root', hasPrecheck: true,
    command: 'ignored', extra: {on: true},
};
const actors = [
    {kind: 'ai', sessionId: '세션', engine: 'agent', turnId: 'turn1'},
    {kind: 'ai', sessionId: ''},
    {kind: 'person', via: 'window'},
    {kind: 'person', via: 'remote', device: '휴대폰 📱'},
    {kind: 'task', scheduleId: 'daily', runId: 'r1'},
    {kind: 'task', scheduleId: 'x'},
];
const results = ['done', 'failed', 'unknown'];
const settle = (result, label, throws = false) => ({result, label, throws});
const first = settle('done', ' \n결과\t   확인 🚀\n');
const second = settle('failed', 'again', true);
const step = (op, changes = {}, answers = {}) => ({
    op, effect: {actor: actors[0], action: 'click', target: '한글 🌱', result: 'done', effectKey: 'key', args: full, ...changes},
    now: 1735689599123, append: 'ok', logThrows: false,
    settles: op === 'intent' ? [first, second] : [], ...answers,
});
const intent = (answers = {}) => step('intent', {}, answers);
const gate = (answers = {}) => step('gate', {}, answers);

export function* cases() {
    yield [intent()];
    for (const actor of actors) for (const result of results) for (const effectKey of [undefined, '', 'key 🔑']) {
        yield [step('gate', {actor, result, effectKey}), step('intent', {actor, result, effectKey})];
    }
    // The original 932531542 shape predates the extended limits and labels.
    const old = {on: true, seconds: 30, timeoutSeconds: 0, exitCode: -1, action: 'run', repeatKind: 'once', hasPrecheck: false};
    for (const args of [old, undefined, null, false, 0, 'run', ['on'], {}, {password: 'ignored', nested: full}]) {
        yield [step('gate', {actor: actors[5], effectKey: undefined, args}), intent({settles: [settle('failed')]})];
    }
    const values = [false, true, 0, -0, -1.5, 1e23, Number.MIN_VALUE, Number.MAX_VALUE,
        NaN, Infinity, -Infinity, 'true', '3', '', null, [], {}, undefined];
    for (const key of keys) for (const v of values) {
        yield [step('prepare', {args: {[key]: v, unknown: 'ignore'}})];
        yield [step('gate', {args: {...full, [key]: v}})];
    }
    for (const [key, options] of Object.entries(choices)) {
        for (const v of [...new Set(Object.values(choices).flat()), ...options.map(x => x.toUpperCase()), ' run', 'hour ', 'other']) {
            yield [step('prepare', {args: {[key]: v}})];
        }
    }
    const spaces = [9,10,11,12,13,32,160,5760,...Array.from({length:11}, (_,i) => 8192+i),
        8232,8233,8239,8287,12288,65279,0,133,6158,8203,8288];
    const texts = [undefined, '', ' \t\n', '한글💫'.repeat(20000), 'x'.repeat(65536),
        ...spaces.map(n => String.fromCodePoint(n).repeat(2))];
    for (const n of [60,120,160]) for (let i = n-3; i <= n+1; ++i) {
        for (const tail of ['😀end', ' \n  🚀', '가', '']) texts.push('a'.repeat(i) + tail);
    }
    for (const text of texts) {
        yield [step('intent', {action: text ?? '', target: text ?? ''}, {settles: [settle('done',text),second]})];
        yield [intent({settles: [settle('failed', text+'A'+text+'B'+text)]})];
    }
    for (const now of [-8640000000000000, -62167219200001, -62167219200000, -1, 0, 1, 951782400000,
        253402300799999, 253402300800000, 8640000000000000]) yield [step('prepare', {}, {now})];
    for (const append of ['ok','false','throw']) for (const result of results) for (const throws of [false,true]) {
        for (const logThrows of [false,true]) {
            const fail = {append: 'throw', logThrows};
            const update = {settles: [settle(result, ' \n x \t y ', throws), second], logThrows};
            yield [intent({append, ...update}), intent(fail), intent(update), gate(fail), gate(fail), gate({append})];
            yield [gate({append}), intent({append, settles: []}), intent(fail), intent(update), intent(update)];
        }
    }
}
