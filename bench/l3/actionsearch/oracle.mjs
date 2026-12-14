import {readFileSync, writeFileSync, openSync, closeSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {catalogs, queries} from './generator.mjs';

const dir = resolve(process.argv[2]);
const read = path => readFileSync(join(dir, 'src', path+'.ts'), 'utf8');
function section(source, start, end) {
  const i = source.indexOf(start);
  const j = end ? source.indexOf(end,i) : source.length;
  assert(i >= 0 && j > i);
  return source.slice(i,j);
}
const search = read('backend/app-action-search');
const cat = read('backend/app-action-catalog');
const desc = read('backend/app-action-descriptions');
const caller = read('backend/app-actions');
const code = [
  ...['shared/session-run','shared/sub-session-types','shared/requests/view-options',
      'shared/app-action-wire','backend/app-action-english'].map(read),
  section(desc,'interface Text ', '/** 목록에서 뺀'),
  section(desc,'export function describeAppAction','export const DESCRIBED_APP_ACTIONS'),
  section(desc,'export const DESCRIBED_APP_ACTIONS',';')+';',
  section(cat,'const CHANNEL_RANK:', 'export function screenGrade'),
  section(cat,'const defaults ='),
  section(search,'export const OTHER_CHANNEL_WINDOW'),
  'function tokenize(query: string) {'+section(search,'const tokens = query.', 'if (!tokens.length)')+'return tokens;}',
  'function valueOfWord(row: any, word: string) {'+section(search,'let value = row.name', 'if (!value)')+'return value;}',
  section(caller,'const PARAM_DEPTH =',';')+';',
  'function listing(catalog, query, channel, offset, language, FIND_LIMIT, budget, listedAction, renderAction) { const topic = query;'+
    section(caller,'const ranked = rankActions(catalog, query);','/** 단일 동작과 계획'),
].join('\n');
const api = new Function('require','__dirname','join',
  stripTypeScriptTypes(code).replace(/^export /gm,'')+
  '\nreturn {tokenize,valueOfWord,listing,rankActions,nativeActionSearch,defaultActions,searchFields,describeAppAction,englishAppAction};');

// Execute the TS caller's list branch in place of the platform-specific addon.
// Requesting a shallower first item means native find would yield null.
let context;
class Search {
  constructor(rows, limit, bytes, window, max) {
    assert.equal(window,8);
    assert.equal(max,5);
    this.limit=limit;
    this.bytes=bytes;
    this.items=new Map(rows.map(r => [r.name,r.item]));
  }
  find(query, channel, offset) {
    const {entries, language} = context;
    let retry=false;
    const item=e=>this.items.get(e.name);
    const {text}=ts.listing(entries,query,channel,offset,language,this.limit,this.bytes,
      item,e=>{retry=true; return item(e);});
    return retry ? null : text;
  }
}
const ts=api(()=>({Search}), dir, join);
const raw=JSON.parse(readFileSync(join(dir,'dist/backend/app-actions.json')));
const real=ts.defaultActions(raw);
assert.equal(real.length,816);
writeFileSync('work/defaultActions.json',JSON.stringify(real));
const hex=s=>'s'+Buffer.from(s??'').toString('hex');
const texts=xs=>[xs.length,...xs.map(hex)];
const ids=xs=>[xs.length,...xs];
const page=s=>s==null?'-':hex(s);
const streams=new Map(['input','oracle','common','expected'].map(f=>[f,openSync('work/'+f,'w')]));
const write=(file,...fields)=>writeFileSync(streams.get(file),fields.join(' ')+'\n');
const counts={};
function probe(input,output) {
  write('common',...input);
  write('expected',input[0],...output);
  counts[input[0]]=(counts[input[0]]??0)+1;
}
for(const [label,entries,language] of catalogs(real)) {
  const render=e=>JSON.stringify({name:e.name,title:language==='ko'?'결과 🐣':'Result',kind:e.kind});
  context={entries,language};
  const positions=new Map(entries.map((e,i)=>[e,i]));
  const batch=[...queries(label,entries,render)];
  for(const file of ['input','common']) write(file,'C',label,entries.length,batch.length);
  const fields=entries.map(e=>ts.searchFields(e));
  for(const [i,e] of entries.entries()){
    for(const file of ['input','common']) write(file,hex(e.name),hex(e.channel),+fields[i].desc,
      hex(ts.describeAppAction(e.name,'ko')),hex(ts.describeAppAction(e.name,'en')),
      hex(ts.englishAppAction(e.name)),hex(e.doc),...texts(Object.keys(e.params.properties)),hex(render(e)));
  }
  probe(['D'],ids(ts.defaultActions(entries).map(e=>positions.get(e))));
  for(const [i,f] of fields.entries()) {
    probe(['F',i],[hex(f.name.toLowerCase()),hex(f.text),...texts(f.keys)]);
    for(const word of ['a','한글','item','session','🔑','🐣',entries[i].kind.toLowerCase()]) {
      if(!word) continue;
      const name=f.name.toLowerCase();
      probe(['W',i,hex(word)],[ts.valueOfWord({...f,name,segments:name.split(/[.-]/)},word)]);
    }
  }
  const caches=new Map();
  for(const [query,channel='',offset=0,limit=20,bytes=8072] of batch) {
    const args=[hex(query),hex(channel),offset,limit,bytes];
    const ranked=ts.rankActions(entries,query).map(e=>positions.get(e));
    const config=limit+':'+bytes;
    if(!caches.has(config)) caches.set(config,entries.slice());
    const result=ts.nativeActionSearch(caches.get(config),query,channel,offset,language,render,limit,bytes);
    assert.equal(result===undefined,!query||query.includes('\0'));
    write('input',...args);
    write('oracle','R',...ids(ranked),page(result));
    probe(['T',hex(query)],texts(ts.tokenize(query)));
    if(result!==undefined) probe(['P',...args.slice(1),...ids(ranked)],[page(result)]);
  }
  console.log(label,entries.length,batch.length);
}
console.log(counts);
for(const fd of streams.values()) closeSync(fd);
