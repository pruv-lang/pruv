import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, seed, randomCount] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(file, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const { ROLE_IDS, RULE_KEYS, ENGINE_LABELS, canon } = oracle;
const hex = value => 'x' + Buffer.from(value).toString('hex');
const emit = (kind, input, expected) => console.log(JSON.stringify([kind, [kind, ...input].join(' '), expected]));
function emptyKind(rep) {
    const kind = oracle.emptyAccountText('codex');
    const kinds = { 'policy.accountRep': () => 'Rep:' + hex(rep), 'policy.accountAuto': () => 'Auto' };
    emit('empty_account_kind', [hex(rep ?? '')], kinds[kind]());
}
const title = key => key[0].toUpperCase() + key.slice(1);
const bit = value => value ? 'true' : 'false';

function accounts(rep, layer, present, runAs, engine, account, scope = false) {
    const fullSession = present ? { engine, account, runAs: runAs || undefined } : undefined;
    const data = { layer, fullSession };
    oracle.setContext({ rules: { delegationAccounts: { codex: rep } } }, data, scope);
    const input = [hex(rep ?? ''), layer, bit(present), bit(runAs), bit((engine ?? 'codex') === 'codex'), hex(account ?? '')];
    const inherited = oracle.inheritedAccount('codex');
    // KD-1: the boundary spells an absent id as the empty string, so Lair's '' chat account reads as the default.
    emit('inherited_account', input, !inherited ? 'Default' : 'Named:' + hex(inherited));
    emptyKind(rep);
}

function target(engine, model, effort, speed) {
    oracle.setSpeeds([{ id: 'turbo', label: 'Fast' }]);
    const label = speed === 'turbo' ? 'Fast' : speed ?? '';
    const result = oracle.targetText({ engine, model, effort, speed });
    emit('target_text', [engine, hex(model), hex(effort ?? ''), hex(label)], hex(result));
}

function diff(current, saved) {
    const result = oracle.policyDiff(current, saved);
    const field = (policy, name, keys) => keys.map(key => hex(canon(policy?.[name]?.[key])));
    const roles = [...result.roles].map(title).join(',');
    const rules = [...result.rules].map(title).join(',');
    emit('policy_diff', [
        ...field(current, 'roles', ROLE_IDS), ...field(saved, 'roles', ROLE_IDS),
        ...field(current, 'rules', RULE_KEYS), ...field(saved, 'rules', RULE_KEYS),
    ], [result.count, roles, rules].join(':'));
}

for (const rep of [undefined, null, 'default', '대표']) {
    for (const layer of ['global', 'project', 'session']) {
        for (const engine of ['codex', 'claude']) {
            for (const account of [undefined, '대화']) accounts(rep, layer, true, false, engine, account);
        }
    }
}
for (const present of [false, true]) {
    for (const runAs of [false, true]) {
        for (const account of [undefined, 'default', '대화']) {
            accounts(undefined, 'session', present, runAs, undefined, account, true);
        }
    }
}

const engines = Object.keys(ENGINE_LABELS);
for (const engine of engines) {
    for (const effort of [undefined, '', 'high']) {
        for (const speed of [undefined, '', 'turbo', 'raw']) target(engine, '모델🙂', effort, speed);
    }
    target(engine, '', undefined, undefined);
}
target('codex', 'x'.repeat(1048576), undefined, undefined);

const values = [undefined, {}, null, false, '', { use: 'delegate', targets: [] }, { targets: [], use: 'delegate' }];
diff({}, undefined);
diff({ preset: 'draft' }, { preset: 'saved' });
for (const [field, keys] of [['roles', ROLE_IDS], ['rules', RULE_KEYS]]) {
    for (const key of keys) {
        for (const left of values) {
            for (const right of values) diff({ [field]: { [key]: left } }, { [field]: { [key]: right } });
        }
    }
}

for (const layer of ['global', 'project', 'session']) {
    for (const present of [false, true]) {
        for (const runAs of [false, true]) {
            for (const engine of ['codex', 'claude']) {
                for (const rep of [undefined, '', 'default', 'name']) accounts(rep, layer, present, runAs, engine, 'chat');
            }
        }
    }
}
const flags = [true, false, null, undefined];
for (const left of flags) {
    for (const right of flags) diff({ rules: { startFallback: left } }, { rules: { startFallback: right } });
}

// Fixed cases (LMAPWXWY-T1): odd characters in every text input. Raw lone surrogates stay host-side (the harness
// reads UTF-8); inside canonical JSON they arrive escaped and are covered here.
let emitted = 0;
const log = console.log;
console.log = line => { emitted++; log(line); };
const odd = [...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\uFEFF'];
for (const c of odd) {
    for (const wrap of [text => c + text, text => text + c]) {
        for (const rep of [wrap(''), wrap('default'), wrap('name')]) accounts(rep, 'session', true, false, 'codex', 'chat');
        for (const account of [wrap(''), wrap('default'), wrap('chat')]) accounts('', 'session', true, false, 'codex', account);
        target('codex', wrap('model'), 'high', 'raw');
        target('codex', 'model', wrap('high'), 'raw');
        target('codex', 'model', 'high', wrap('raw'));
    }
}
for (const c of [...odd, '\uD800', '\uDC00']) {
    for (const wrap of [text => c + text, text => text + c]) {
        for (const text of [wrap(''), wrap('{}'), wrap('undefined')]) {
            diff({ roles: { research: text }, rules: { notes: text } }, { roles: { research: '' }, rules: { notes: '' } });
            diff({ roles: { docs: { [text]: 1 } }, rules: { startFallback: text } }, { roles: { docs: {} } });
        }
    }
}
accounts('', 'session', true, false, 'codex', '');
target('codex', '', '', '');
const every = value => ({
    roles: Object.fromEntries(ROLE_IDS.map(key => [key, { [value]: 1 }])),
    rules: Object.fromEntries(RULE_KEYS.map(key => [key, value])),
});
diff(every('a'), every('a'));
diff(every('a'), every('b'));
diff({}, {});
console.log = log;
console.error(`fixed cases: ${emitted}`);

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state * n / 4294967296);
}
const choose = items => items[pick(items.length)];
const object = keys => Object.fromEntries(keys.map(key => [key, choose(values)]));
const policy = () => ({ roles: object(ROLE_IDS), rules: object(RULE_KEYS) });
for (let i = 0; i < Number(randomCount); i++) {
    accounts(choose([undefined, null, 'default', 'rep🙂']), choose(['global', 'project', 'session']),
        !!pick(2), !!pick(2), choose([undefined, 'codex', 'claude']), choose([undefined, 'chat', 'default']));
    target(choose(engines), choose(['', '모델🙂', 'A\0B\n', 'model · name']), choose([undefined, '', 'low']),
        choose([undefined, '', 'turbo', 'raw']));
    diff(policy(), policy());
}
