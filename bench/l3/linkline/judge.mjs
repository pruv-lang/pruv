import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [oracleFile, seed, randomCount] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(oracleFile, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const hex = s => 'x' + Buffer.from(s).toString('hex');
const bits = [false, true];
const token = flag => Number(flag);
const emit = (kind, fields, expected) =>
    console.log(JSON.stringify([kind, [kind, ...fields].join(' '), expected]));

const partsByKey = new Map([
    ['pendingSetupCli', 'PendingSetupCli'], ['pendingSetupLink', 'PendingSetupLink'],
    ['pendingCli', 'PendingCli'], ['pendingLink', 'PendingLink'],
    ['fromCli', 'FromCli'], ['fromLink', 'FromLink'], ['pickFolder', 'PickFolder'],
].map(([key, kind]) => ['composer.link.' + key, kind]));
const actionsByKey = new Map([
    ['replace', 'Replace'], ['discard', 'Discard'], ['dontSend', 'DontSend'],
    ['close', 'Close'], ['pickFolderButton', 'PickFolder'],
].map(([key, kind]) => ['composer.link.' + key, kind]));

function planCase(keyKind, terminal, hasSlot, incoming, shown, empty, hold) {
    const pane = { id: 'pane', terminal, showingNew: keyKind !== 'None' };
    const session = keyKind === 'Session' ? { id: 'session' } : null;
    const key = session?.id ?? (pane.showingNew ? oracle.newKey(pane) : null);
    const slot = { seq: 1, incoming, shown };
    if (hold) slot.hold = { paneId: pane.id };
    oracle.resetOracle(empty ? ' \t\u00a0' : ' draft ');
    if (hasSlot && key !== null) oracle.slots.set(key, slot);
    const plan = oracle.linePlan(pane, session);
    const closed = oracle.flushOracle();
    const parts = [];
    let noteCount = 0;
    for (const value of plan?.text ? plan.text.split(' ') : []) {
        if (/^note\d+$/.test(value)) {
            if (value !== 'note' + noteCount) throw new Error('Unexpected note order');
            if (noteCount === 0) parts.push('Notes(1)');
            else parts[parts.length - 1] = `Notes(${noteCount + 1})`;
            noteCount++;
        } else {
            const kind = partsByKey.get(value);
            if (!kind) throw new Error(`Unexpected part ${value}`);
            parts.push(kind);
        }
    }
    const actions = (plan?.actions ?? []).map(({ label }) => {
        const kind = actionsByKey.get(label);
        if (!kind) throw new Error(`Unexpected action ${label}`);
        return kind;
    });
    emit('plan', [
        keyKind, token(terminal), token(hasSlot), token(empty), token(hold),
        incoming ? String(token(incoming.source === 'cli')) + token(incoming.prompt !== undefined) : '-',
        shown ? String(token(shown.source === 'cli')) + token(shown.text) + token(Boolean(shown.ticket)) + shown.notes.length : '-',
    ], plan || closed ? `${parts.join(',')};${actions.join(',')};${token(closed)}` : '-');
}

const incomingStates = [undefined];
const shownStates = [undefined];
for (const source of ['cli', 'link']) {
    for (const prompt of [undefined, '']) incomingStates.push({ source, prompt });
    for (const text of bits) for (const ticket of [undefined, 'ticket']) {
        for (const notes of [[], ['note0'], ['note0', 'note1']]) shownStates.push({ source, text, ticket, notes });
    }
}
for (const key of ['None', 'Session', 'New']) {
    for (const terminal of bits) for (const slot of bits) for (const empty of bits) for (const hold of bits) {
        for (const incoming of incomingStates) for (const shown of shownStates) {
            planCase(key, terminal, slot, incoming, shown, empty, hold);
        }
    }
}

for (const matches of bits) for (const showingNew of bits) for (const terminal of bits) {
    const pane = { id: 'pane', showingNew, terminal };
    oracle.resetOracle(undefined);
    oracle.slots.set(oracle.newKey(pane), { hold: { paneId: matches ? pane.id : 'other' } });
    emit('hold', [matches, showingNew, terminal].map(token), String(token(oracle.holdActive(pane))));
}

function keyCase(value) {
    emit('prefix', [hex(value)], String(token(oracle.isNewKey(value))));
    emit('new_key', [hex(value)], hex(oracle.newKey({ id: value })));
}
for (const value of ['', 'n', 'ne', 'new', 'new:', 'new::', 'New:', 'xnew:', 'new：',
    'new:한🙂', 'new:\0\n', ' new:', 'new:' + 'x'.repeat(1048572)]) keyCase(value);

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state * n / 4294967296);
}
const alphabet = [...'new:NEW：한🙂é\0\n '];
for (let i = 0; i < Number(randomCount); i++) {
    const prefix = ['', 'new:', 'new', 'New:'][pick(4)];
    const suffix = Array.from({ length: pick(41) }, () => alphabet[pick(alphabet.length)]).join('');
    keyCase(prefix + suffix);
}
