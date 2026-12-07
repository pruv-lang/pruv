import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, seed, randomCount] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(file, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const { ROLE_IDS, RULE_KEYS, ENGINE_LABELS, canon } = oracle;
const hex = value => 'x' + Buffer.from(value).toString('hex');
const emit = (kind, input, expected) => console.log(JSON.stringify([kind, [kind, ...input].join(' '), expected]));
const title = key => key[0].toUpperCase() + key.slice(1);
const bit = value => value ? 'true' : 'false';

function accounts(rep, layer, present, runAs, engine, account, scope = false) {
    const fullSession = present ? { engine, account, runAs: runAs || undefined } : undefined;
    const data = { layer, fullSession };
    oracle.setContext({ rules: { delegationAccounts: { codex: rep } } }, data, scope);
    const input = [hex(rep ?? ''), layer, bit(present), bit(runAs), bit((engine ?? 'codex') === 'codex'), hex(account ?? '')];
    const inherited = oracle.inheritedAccount('codex');
    emit('inherited_account', input, inherited === undefined ? 'Default' : 'Named:' + hex(inherited));
    const kind = oracle.emptyAccountText('codex');
    const name = oracle.accountName();
    const kinds = {
        'policy.accountRep': () => 'Rep:' + hex(rep),
        'policy.accountMain': () => 'Main',
        'policy.accountDefault': () => 'Default',
        'policy.accountChat': () => name === 'policy.accountDefault' && account === undefined
            ? 'ChatDefault' : 'Chat:' + hex(name === 'policy.accountDefault' ? 'default' : name),
    };
    emit('empty_account_kind', input, kinds[kind]());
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
