import { contractEvents } from './contract_cases.mjs';
const strings = values => Array.isArray(values) ? values.filter(x => typeof x === 'string') : [];
const records = values => Array.isArray(values)
  ? values.filter(x => x && typeof x === 'object' && !Array.isArray(x)) : [];
export function encode(events) {
  const parts = [events.length];
  const str = s => parts.push(Buffer.from(typeof s === 'string' ? s : '').toString('hex'));
  const opt = s => typeof s === 'string' ? str(s) : parts.push('-');
  const ms = n => parts.push(Number.isSafeInteger(n) ? n : '-');
  for (const [method, step, params] of events) {
    const it = params?.item ?? {};
    parts.push(method === 'close' ? method : step);
    str(it.id); str(it.type); str(it.status);
    ms(params?.startedAtMs); ms(params?.completedAtMs);
    str(it.query); str(it.action?.type); str(it.action?.query);
    const queries = strings(it.action?.queries);
    parts.push(queries.length);
    queries.forEach(str);
    str(it.action?.url); str(it.action?.pattern);
    const hits = records(it.results);
    parts.push(hits.length);
    for (const h of hits) { str(h.url); str(h.title); str(h.snippet); }
    str(it.path); opt(it.revisedPrompt); str(it.revised_prompt); opt(it.savedPath); str(it.saved_path);
    const changes = records(it.changes);
    parts.push(changes.length);
    for (const c of changes) { str(c.path); str(c.kind?.move_path); str(c.kind?.type); str(c.diff); }
  }
  return parts.join('\t');
}
const done = (type, fields={}, id='c', timing={completedAtMs:3000}) =>
  ['item','item/completed',{item:{type,id,...fields},...timing}];
const start = (type, fields={}, id='c') =>
  ['item','item/started',{item:{type,id,...fields},startedAtMs:1000}];
const close = ['close'];
const results = [{url:'https://example.org/한글',title:'제목',snippet:'details',domain:'example.org'},
  {url:''}, 10, null, {url:'https://example.net',title:'',snippet:''}];
const action = {type:'search',query:'direct',queries:['first','second'],url:'https://example.org',pattern:'what'};
const web = (action, fields={}) => done('webSearch',{action,...fields});
const generation = {revisedPrompt:'  ### **그림 👋**\nnext  ', savedPath:'/synthetic/img1.png', result:'discard'};
const changes = [
  {path:'예시.txt',kind:{type:'add'},diff:'+++ a\n+added\n+\n++body\n--- b\n-removed'},
  {path:'A',kind:{type:'update',move_path:'B'},diff:'-old\n+new'},
  {path:'gone.rs',kind:{type:'delete'},diff:'--- gone.rs\n-removed'},
];
export function cases() {
  const all = [
    [web({type:'search',query:'x'.repeat(299)+'🚀'})],
    [done('imageGeneration',{revisedPrompt:'x'.repeat(499)+'🚀',savedPath:'split'})],
    [], [close], [done('unknown')], [done('webSearch',{query:'skip'},'')], [done('imageView',{},'x'.repeat(201))],
    [start('webSearch',{action}),web(action,{query:'top query',results})],
    [web(undefined,{query:'legacy'})], [web(undefined)], [web({type:'unknown'},{query:'top'})],
    [web({...action,query:'',queries:[false,null,'','next']})], [web({type:'search',queries:[null,'한글','🚀']})],
    [web({type:'search',query:'🚀'.repeat(151)})], [web({type:'search',queries:['a','b','c']})],
    [done('imageView',{path:'C:\\Users\\test\\사진.png'})], [done('imageView',{path:'invalid\0path'})],
    [done('imageView',{path:'👋'.repeat(2048)})], [done('imageView',{path:'👋'.repeat(2049)})],
    [start('imageGeneration',generation),done('imageGeneration',generation)],
    [done('imageGeneration',{revised_prompt:'old prompt',saved_path:'old.png'})],
    [done('imageGeneration',{revisedPrompt:'',revised_prompt:'unused',savedPath:'',saved_path:'unused'})],
    [done('imageGeneration',{revisedPrompt:'\ufeff\n \u3000',savedPath:'no-prompt'})],
    [done('imageGeneration',{revisedPrompt:'한'.repeat(510),savedPath:'long'})],
    [done('fileChange',{changes})], [done('fileChange',{changes:[{},...changes,null]})],
    [done('fileChange',{changes:[{kind:{move_path:'이동'}}]})],
    [done('fileChange',{changes:[{path:'big',diff:'\n+abc\n-xyz'.repeat(400)}]})],
    [done('fileChange',{changes:[{path:'header-only',diff:'--- a\n+++ b'}]})],
    [start('contextCompaction'),done('contextCompaction'),close],
    [start('unknown'),done('imageView',{path:'a'},'c',{startedAtMs:12,completedAtMs:45})],
    [done('imageView',{path:'two'},'b',{startedAtMs:0,completedAtMs:7}),done('contextCompaction',{},'b')],
    [done('fileChange',{},'c',{startedAtMs:-100,completedAtMs:8640000000000000})],
    [close,web(action,{results}),done('imageGeneration',generation),close],
    [...Array.from({length:200},(_,i)=>start('contextCompaction',{},String(i))),
      web(action,{results}),web(action),done('imageGeneration',generation,'image'),done('contextCompaction',{},'2')],
  ];
  for (const type of ['search','openPage','open_page','findInPage','find_in_page']) {
    for (const status of ['completed','failed','interrupted']) {
      all.push([web({type,url:action.url,pattern:'한'.repeat(301)},{status,results})],
        [web({type,url:action.url,pattern:'look up'},{status})], [web({type},{status})]);
    }
  }
  for (const type of ['contextCompaction','imageView','imageGeneration','webSearch','fileChange']) {
    for (const status of [undefined,'completed','failed','declined','interrupted','inProgress','unknown']) {
      all.push([start(type),done(type,{...generation,status}),close]);
    }
  }
  for (const record of contractEvents()) {
    all.push([start('imageView',{path:'img'}),['item','item/completed',{item:record}],done('imageView',{path:'img'})]);
  }
  return all;
}
