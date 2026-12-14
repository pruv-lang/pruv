import { readFileSync, openSync, writeFileSync, closeSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import assert from 'node:assert/strict';
import { cases } from './generator.mjs';

const read = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
const moduleURL = source => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64');
const shared = moduleURL(read('shared/request-source'));
assert.equal((await import(shared)).REQUEST_TITLE_MAX,120);
const original = read('backend/provider-accounts');
const provider = moduleURL([
  original.match(/^export const REDACTED = .*$/m)[0],
  original.slice(original.indexOf('const everKeys ='),original.indexOf('function rememberRedacted(')),
  original.slice(original.indexOf('export function redactProviderKeys('),original.indexOf('\n}',original.indexOf('function tablesOf('))+2),
  'export { everKeys, everKeysEscaped };'
].join('\n'));
const registry = await import(provider);
const crypto = moduleURL('export const ids = []; export function randomUUID(){ if (!ids.length) throw Error("no UUID"); return ids.shift(); }');
const { ids } = await import(crypto);
const api = await import(moduleURL(read('backend/request-source')
  .replace('node:crypto',crypto).replace('../shared/request-source',shared).replace('./provider-accounts',provider)));

// Token encoding for the test driver only. Every field in the projected record
// has a fixed position. Missing fields and empty results remain distinct.
const str = s => ['s'+Buffer.from(s).toString('hex')];
const opt = f => x => x === undefined ? [0] : [1,...f(x)];
const vec = f => xs => [xs.length,...xs.flatMap(f)];
const val = x => [x];
const record = fields => obj => {
  for (const k of Object.keys(obj)) assert.ok(Object.hasOwn(fields,k),k);
  return Object.entries(fields).flatMap(([key,f])=>f(obj[key]));
};
const os=opt(str), strings=vec(str);
const source=record({kind:val,id:str,sessionId:os,senderTitle:os,title:str});
const fields={requestSource:opt(record({message:opt(source),result:opt(vec(source))}))};
const merged=opt(vec(record({id:str,text:str,createdAt:str,attachmentIds:opt(strings),...fields})));
const reproduced=record({...fields,merged});
const delivered=record({delegationIds:strings,chars:val,text:os,childIds:opt(strings)});
const turn=record({id:str,...fields,merged,delivery:opt(delivered)});
const items=vec(record({id:str,state:val,text:str,delivery:opt(strings),attachments:opt(vec(record({id:str})))}));
const session=record({parent:opt(record({sessionId:str})),queue:opt(items),branch:opt(record({first:opt(turn)})),turns:x=>vec(turn)(x??[])});
const spec=record({id:str,merged,recovery:opt(record({chain:record({origin:str}),redeliver:opt(delivered)})),fromQueue:opt(items),originApproval:os});
const delivery=record({included:strings,text:str,childIds:strings,sources:vec(source)});
function sender(s) {
  if (!s) return ['unknown'];
  if (s.via==='ai') return ['ai',...str(s.sessionId),...os(s.sessionTitle)];
  if (s.via==='remote') return ['remote',...str(s.deviceId),...os(s.deviceName),...opt(record({sessionTitle:os,sessionId:os}))(s.ai)];
  assert.equal(s.via,'local');
  return ['local'];
}

function judge(c) {
  registry.everKeys.clear();
  registry.everKeysEscaped.clear();
  for (const key of c.keys??[]) (key.includes('\\\\') ? registry.everKeysEscaped : registry.everKeys).add(key);
  switch (c.op) {
    case 'title': return [[...str(c.text),...strings(c.keys)],str(api.requestTitle(c.text))];
    case 'redact': return [[...str(c.text),...strings(c.keys)],str(registry.redactProviderKeys(c.text))];
    case 'incoming': {
      const input=[...os(c.session.parent?.sessionId),...sender(c.from),...str(c.text),...os(c.title),...opt(source)(c.scheduled),...strings(c.keys)];
      const output=api.incomingRequestSource(c.session,c.from,c.text,c.title,c.scheduled);
      assert.ok(!output.requestSource || Object.keys(output.requestSource).join()==='message');
      return [input,opt(source)(output.requestSource?.message)];
    }
    case 'reproduce': {
      ids.splice(0,ids.length,...c.uuids);
      const options={...c.options,attachmentId:c.files ? id=>c.files[id] : undefined};
      return [[...turn(c.turn),...str(options.id),options.copyMessage,options.copyResults,
        ...vec(([k,v])=>[...str(k),...str(v)])(Object.entries(c.files??{})),...strings(c.uuids)],
        reproduced(api.reproducedRequestSource(c.turn,options))];
    }
    case 'queue': return [[...session(c.session),...spec(c.spec)],items(api.queuedDeliveriesForStart(c.session,c.spec))];
    case 'clear': {
      const input=[...opt(turn)(c.first),c.carried];
      api.clearBranchSource(c.first,c.carried);
      return [input,opt(turn)(c.first)];
    }
    case 'apply': {
      const input=[...session(c.session),...turn(c.turn),...spec(c.spec),...delivery(c.delivery)];
      const carried=api.applyTurnDelivery(c.session,c.turn,c.spec,c.delivery);
      return [input,[carried,...session(c.session),...turn(c.turn)]];
    }
    default: throw Error(c.op);
  }
}
const input=openSync('work/inputs','w'), output=openSync('work/oracle','w');
for (const row of cases()) {
  const [args,expected]=judge(structuredClone(row));
  writeFileSync(input,[row.op,...args].join(' ')+'\n');
  writeFileSync(output,[row.op,...expected].join(' ')+'\n');
}
closeSync(input);
closeSync(output);
