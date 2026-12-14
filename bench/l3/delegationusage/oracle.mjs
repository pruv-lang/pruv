import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const ts = name => readFileSync(process.argv[2]+'/src/'+name+'.ts','utf8');
const write = ts('backend/delegation-write');
const source = [
  ts('logic/records').match(/^export function copiedTurn\b.*$/m)[0],
  ts('backend/requests/common').match(/^export const RUNNING = .*$/m)[0],
  write.match(/^const LIVE = [^]*?^export const attemptAccount = [^]*?;$/m)[0],
  ts('backend/delegation/usage').replace(/^import .*$/gm,'')
].join('\n');
const api = Function('"use strict";\n'+stripTypeScriptTypes(source).replace(/^export /gm,'')+
  '\nreturn {usageOf,directUsageOf,usageRowOf,addUsageRow,delegationUsageTotal,delegationRowUsage,usageExecutions,attemptAccount};')();

const str = x => x===undefined ? '-' : 's'+Buffer.from(x).toString('hex');
const bit = x => +Boolean(x);
const num = x => x==null ? '-' : x;
const list = (xs,f) => [xs?.length??0,...(xs??[]).flatMap(f)];
const opt = (x,f) => x==null ? [0] : [1,...f(x)];
const account = a => [str(a?.id),str(a?.name)];
const tokens = u => [u.inputTokens,num(u.cachedInputTokens),u.outputTokens,num(u.cacheWriteTokens)];
const usage = e => [...opt(e.usage,tokens),num(e.costUsd)];
const execution = e => [str(e.engine),...account(e.account),...usage(e)];
const turn = t => [str(t.execution?.engine),bit(t.copiedFrom),bit(t.imported),str(t.dispatch),
  str(t.interruption),str(t.status),...usage(t)];
const attempt = a => [str(a.status),bit(a.workerStarted),bit(a.defaultAccount),
  ...list(a.engineModels,str),...list(a.priorUsage,execution),...execution(a)];
const item = d => [str(d.mode),str(d.status),str(d.role),...execution(d),...list(d.priorUsage,execution),
  ...list(d.write?.attempts,attempt)];
const compact = c => [str(c.kind),str(c.status),str(c.restart?.reusedId),bit(c.restart?.newWork),...usage(c)];
const tally = t => [t.runs??t.requests??t.count,t.known,...tokens(t),num(t.costUsd),num(t.costKnown)];
const row = r => [str(r.engine??r.role),...tally(r)];
const bits = x => {
  if (typeof x!=='number') return x;
  const b = Buffer.alloc(8);
  b.writeDoubleBE(x);
  return b.toString('hex');
};
function checkFields(file,type,obj) {
  const body = ts('shared/'+file).split('export interface '+type+' ')[1].split('\n}')[0];
  for (const [,name] of body.matchAll(/^  (\w+)\??:/gm)) assert.ok(obj[name]!==undefined,type+'.'+name);
}
const inputs=[], outputs=[];
for (const s of cases()) {
  if (!inputs.length) {
    checkFields('contracts','Session',s);
    checkFields('contracts','Turn',s.turns[0]);
    checkFields('delegation-types','Delegation',s.delegations[0]);
    checkFields('delegation-types','DelegationAttempt',s.delegations[0].write.attempts[0]);
    checkFields('delegation-types','DelegationWrite',s.delegations[0].write);
    checkFields('delegation-types','Usage',s.turns[0].usage);
    checkFields('handoff-record','Compaction',s.compactions[0]);
  }
  const events=[];
  for (const d of s.delegations??[]) {
    api.usageExecutions(d,(e,a)=>events.push([{...e,account:a},d.role]));
  }
  inputs.push([...list(s.turns,turn),...list(s.canceledUsage,row),...list(s.delegations,item),
    ...list(s.compactions,compact),...list(events,([e,r])=>[...execution(e),str(r)])].join(' '));
  const merged=new Map();
  for (const line of s.canceledUsage??[]) api.addUsageRow(merged,line);
  const r=api.usageOf(s);
  assert.deepEqual(r.engines,api.directUsageOf(s).engines);
  const rows = xs => list(xs,x=>row(x).map(bits));
  const out = [...rows(r.engines),...rows(r.delegations),...rows(r.delegationRoles),
    ...list(r.delegationAccounts,a=>[str(a.engine),str(a.account),str(a.name),...tally(a).map(bits)]),
    ...opt(r.summaries,t=>tally(t).map(bits)),bits(r.compactions),...rows([...merged.values()])];
  for (const t of s.turns) out.push(...opt(api.usageRowOf(t),x=>row(x).map(bits)));
  for (const d of s.delegations??[]) {
    out.push(...opt(api.delegationUsageTotal(d),t=>tally(t).map(bits)),
      ...opt(api.delegationRowUsage(d),t=>[t.runs,t.known,...tokens(t)].map(bits)));
    for (const a of d.write?.attempts??[]) out.push(...account(api.attemptAccount(d,a)));
  }
  outputs.push(out.join(' '));
}
writeFileSync('work/inputs',inputs.join('\n')+'\n');
writeFileSync('work/oracle',outputs.join('\n')+'\n');
