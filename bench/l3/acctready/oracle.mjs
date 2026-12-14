import {stripTypeScriptTypes} from 'node:module';
import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const read = file => readFileSync(process.argv[2]+'/src/'+file+'.ts','utf8');
const wire = read('shared/i18n/wire').match(/^export function wire<[^]*?^}/m)[0];
const constants = read('backend/provider-accounts').match(/^export const PROVIDER_(KEY_WAIT|NEEDS_KEY|SERVER)_(MESSAGE|WIRE).*$/gm);
assert.equal(constants.length,6);
const code = stripTypeScriptTypes(read('backend/delegation/account-readiness'))
    .replace(/^import [^;]+;/gm, '');
const module = [stripTypeScriptTypes(wire+'\n'+constants.join('\n')), code,
    'export {delegationAccountBlock};',
    'let deps; export function fixture(d) { deps = d; }',
    'const providerKeysReceived = () => deps.received();',
    'const providerKeyOf = id => deps.key(id);',
    'const startCandidates = (...args) => deps.start(...args);',
    'const createSessionCreator = d => d;'].join('\n');
const ts = await import('data:text/javascript;base64,'+Buffer.from(module).toString('base64'));
const text = v => v === undefined ? '-' : 's'+Buffer.from(v).toString('hex');
const flag = v => v === undefined ? '-' : +v;
const opt = (v, f) => v === undefined ? [0] : [1,...f(v)];
const info = i => [text(i.state),+i.available,text(i.detail),text(i.minimumVersion)];
function translation(w) {
    return opt(w, o => {
        const args = Object.entries(o.args ?? {});
        return [text(o.key),args.length,...args.flatMap(([k,v]) =>
            [text(k),typeof v === 'string' ? text(v) : v])];
    });
}
const ready = v => opt(v, r => [text(r.engine),text(r.name),...info(r.info),
    text(r.blocked),...translation(r.blockedI18n),flag(r.creditUse)]);
const candidate = c => [text(c.account),text(c.name),...info(c.info),+c.creditUse,+c.metered,+c.preferred,flag(c.unusable)];
const input = openSync('work/inputs','w'), output = openSync('work/oracle','w');
for (const {id,account,auth:a,server,info:state,queries,engine,list,login,sender,fromSchedule} of cases()) {
    const root = sender?.via === 'ai' ? sender.root : sender;
    writeFileSync(input,[text(id),...opt(account, c => [text(c.id),text(c.engine),text(c.name),
        +!!c.providerInvalid,flag(c.provider?.needsKey),flag(c.creditUse)]),
        +a.blocked,text(a.message),...translation(a.error),+a.received,+a.hasKey,+server,...info(state),
        queries.length,...queries.flatMap(([k,r])=>[text(k),...ready(r)]),text(engine),
        list.length,...list.flatMap(candidate),text(login),sender?.via ?? '-',root?.via ?? '-',
        flag(root?.scheduled),text(sender?.sessionId ?? ''),text(sender?.turnId ?? ''),+fromSchedule].join(' ')+'\n');
    const calls = [], policy = [];
    const call = (kind,...args) => calls.push([kind,...args.map(text)]);
    let index = 0;
    function lookup(k) {
        assert.equal(queries[index][0], k);
        call('lookup',k);
        return queries[index][1];
    }
    ts.fixture({
        received() { call('received'); return a.received; },
        key(k) { call('key',k); return a.hasKey ? 'synthetic' : undefined; },
        start(e,preferred,deps) {
            assert.equal(e,engine);
            for (; index<queries.length; index++) policy.push(deps.accountReadiness(queries[index][0]));
            return structuredClone(list);
        }
    });
    const auth = {
        blocked(k) { call('blocked',k); return a.blocked; },
        blockedMessage(k) { call('message',k); return a.message; },
        blockedError(k) { call('error',k); return {i18n:a.error}; }
    };
    const block = account && ts.delegationAccountBlock(account,auth,server);
    const r = ts.delegationAccountReadiness(id,account,auth,server,k=>{call('state',k); return state;});
    if (r) for (const k of ['blocked','blockedI18n','creditUse']) assert.equal(Object.hasOwn(r,k), r[k] !== undefined);
    const p = ts.policyAccounts({accountReadiness:lookup,engineLoginName(e){call('login',e);return login;}});
    for (;index<2;index++) policy.push(p.accounts(queries[index][0]));
    const candidates = p.candidates(engine,undefined);
    const d = ts.scheduledSessionCreator({startAccount:{defaultCreditUse:()=>true,
        accountReadiness(k){call('lookup',k);return queries[0][1];}}}).startAccount;
    const defaultCredit = d.defaultCreditUse(engine), scheduled = d.accountReadiness(id);
    const origin = ts.scheduleOriginOf((s,t)=>{call('schedule',s,t);return fromSchedule;})(sender);
    writeFileSync(output,[...opt(block,b=>[text(b.text),...translation(b.i18n)]),...ready(r),
        policy.length,...policy.flatMap(ready),candidates.length,...candidates.flatMap(candidate),
        ...ready(scheduled),+defaultCredit,+origin,calls.length,...calls.flat()].join(' ')+'\n');
}
closeSync(input);
closeSync(output);
