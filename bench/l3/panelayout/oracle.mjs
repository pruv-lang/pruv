import { readFileSync, openSync, writeFileSync, closeSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import assert from 'node:assert/strict';
import { cases } from './generator.mjs';

const read = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
const url = s => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(s)).toString('base64');
// The only reference to DOCK_EDGES is a type alias outside this port.
const treeURL = url(read('logic/pane-layout-tree')
  .replace(/^import \{ DOCK_EDGES \} .*$/m,'')
  .replace('../shared/session-run',url(read('shared/session-run'))));
const {MAX_LEAVES,SIZE_A_MIN,SIZE_A_MAX} = await import(treeURL);
assert.deepEqual([MAX_LEAVES,SIZE_A_MIN,SIZE_A_MAX],[16,0.05,0.95]);
const api = await import(url(read('logic/pane-layout-spec').replace('./pane-layout-tree',treeURL)));
const hex = s => 's'+Buffer.from(s).toString('hex');
const list = xs => [xs.length,...xs.map(hex)];
const bits = x => {
  const b=Buffer.alloc(8);
  b.writeDoubleBE(x);
  return b.readBigUInt64BE().toString();
};
const item = ({share,node}) => share+':'+(node.type==='pane' ? (node.pane??'+') :
  node.dir+'['+node.items.map(item).join(',')+']');
const dump = t => t.type==='leaf' ? 'L'+Buffer.byteLength(t.paneId)+':'+t.paneId :
  t.dir.toUpperCase()+bits(t.sizeA)+'['+dump(t.a)+dump(t.b)+']';
function decorate(t,path=[]) {
  return t.type==='leaf' ? t : {...t,path,keep:[0.6,0.4],
    a:decorate(t.a,[...path,'a']),b:decorate(t.b,[...path,'b'])};
}
const input=openSync('work/inputs','w'), output=openSync('work/oracle','w');
let roundTrips=0;
const stats={}, repeated={};
function check(text,count,tag,mode,round) {
  const ids=Array.from({length:count},(_,i)=>'칸🧩'+(i+1));
  if (mode==='empty') ids[0]='';
  if (mode==='long') ids[0]='가😀'.repeat(4096);
  const fresh=Array.from({length:Math.min(MAX_LEAVES,text.split('+').length-1)},(_,i)=>'new:'+i);
  let lookup=[],formatted,row;
  const result=api.parseLayoutSpec(text,count);
  const key=result.ok?'ok':result.error;
  if (!round) repeated[key]=(repeated[key]??0)+1;
  stats[key]=(stats[key]??0)+1;
  if (!result.ok) row=key;
  else {
    let next=0;
    const tree=api.treeFromSpec(result.spec,n=>ids[n-1],()=>fresh[next++]);
    assert.equal(next,fresh.length);
    lookup=ids.concat(fresh);
    if (mode==='reverse') lookup.reverse();
    if (mode==='missing') lookup.shift();
    if (mode==='duplicate') lookup[1]=lookup[0];
    formatted=api.formatLayout(tree,lookup);
    assert.equal(api.formatLayout(decorate(tree),lookup),formatted);
    row=item({share:1,node:result.spec})+'|'+dump(tree)+'|'+formatted;
  }
  writeFileSync(input,[tag,hex(text),count,...list(ids),...list(fresh),...list(lookup)].join(' ')+'\n');
  writeFileSync(output,hex(row)+'\n');
  if (round && result.ok) {
    roundTrips++;
    check(formatted,lookup.length,'-','normal',false);
  }
}
for (const [text,count,tag='-',mode='normal'] of cases()) check(text,count,tag,mode,true);
closeSync(input);
closeSync(output);
console.log({stats,roundTrips,repeated});
