// Each sequence owns its platform and plan folder. The clock advances only on tick.
const records = a => Array.isArray(a) ? a.filter(x => x && typeof x === 'object' && !Array.isArray(x)) : [];
export function encode(events) {
  const parts = [];
  const str = s => parts.push(Buffer.from(typeof s === 'string' ? s : '').toString('hex'));
  const opt = s => typeof s === 'string' ? str(s) : parts.push('-');
  const flag = b => parts.push(b ? 1 : 0);
  const header = v => { parts.push(Number.isSafeInteger(v) ? v : '-'); opt(v); };
  flag(events.windows);
  str(events.planFolder);
  str(events.windows ? 'C:\\work' : '/work');
  let now = 1700000000000;
  parts.push(events.filter(([method]) => method !== 'tick').length);
  for (const [method, block, arg, declined] of events) {
    if (method === 'tick') { now += block; continue; }
    parts.push(method, now);
    const result = method === 'toolResult';
    const input = block?.input;
    const detail = result ? arg : undefined;
    str(result ? block?.tool_use_id : block?.id); str(block?.name); str(result ? undefined : arg);
    opt(input?.file_path); opt(input?.notebook_path); str(input?.path); str(input?.content);
    flag(block?.is_error === true); flag(declined === true); opt(block?.content);
    const messages = records(block?.content);
    parts.push(messages.length);
    for (const m of messages) { opt(m.text); opt(m.type); }
    flag(detail !== undefined); str(detail?.type); flag(detail?.originalFile === null);
    opt(detail?.filePath); opt(detail?.content);
    const hunks = records(detail?.structuredPatch);
    parts.push(hunks.length);
    for (const h of hunks) {
      header(h.oldStart); header(h.oldLines); header(h.newStart); header(h.newLines);
      const lines = Array.isArray(h.lines) ? h.lines.filter(s => typeof s === 'string') : [];
      parts.push(lines.length);
      lines.forEach(str);
    }
  }
  return parts.join('\t');
}
const changes = ['changes'];
const close = ['close'];
const start = (name, id='a', note='n') => ['toolStart',{name,id},note];
const use = (name,input,id='a',note) => ['toolUse',{name,id,input},note];
const result = (detail,id='a',content='ok',is_error=false,declined=false) =>
  ['toolResult',{tool_use_id:id,content,is_error},detail,declined];
const patch = { type:'update',originalFile:'old',structuredPatch:[
  {oldStart:1,oldLines:2,newStart:1,newLines:3,lines:['-a',' 한글','+b','+c']},
  {oldStart:5,oldLines:1,newStart:6,newLines:1,lines:['---','+++','',null]},
]};
const created = {type:'create',filePath:'/tmp/synthetic',content:'a\n한글\n'};
const body = {file_path:'예제.txt',content:'input\n'};
const tools = ['Write','Edit','MultiEdit','NotebookEdit'];
const planned = (windows,planFolder,events) => Object.assign(events,{windows,planFolder});
export function cases() {
  const rows = [
    [],[changes],[close,changes],[result(created),changes],
    [use('Write',body),result({originalFile:null}),changes],
    [use('Write',body),result({originalFile:null,content:''}),changes],
    [use('Edit',body),result({originalFile:null}),changes],
    [use('Edit',body),result({structuredPatch:[{},null,{oldStart:'legacy',newStart:-2,lines:['+ok','-bad']}] }),changes],
    [use('Write',body),result({filePath:''},'a',[{type:'text',text:'fallback'},{type:'img'}]),changes],
    [use('NotebookEdit',{notebook_path:'note.ipynb',path:'old'}),result(patch),changes],
    [use('Write',{file_path:'',notebook_path:'skip'}),result(undefined,'a',[{text:'a'},{type:'img'},{type:''},{text:''}]),changes],
    [start('Edit'),start('Write'),result(created),use('Edit',body),result(patch),changes],
    [use('Write',body),use('Edit',{file_path:'other'}),start('Write'),result(created),result(created),changes],
    [use('Write',body),close,result(created),changes,close],
    [close,start('Edit'),use('Edit',body),result(patch),changes],
    [use('Edit',body,''),use('Edit',body,'👋'.repeat(101)),start(''),changes],
    [start('Write','👋'.repeat(100)),['tick',8],use('Write',body,'👋'.repeat(100)),result(created,'👋'.repeat(100)),changes],
    [use('Write',body),result({type:'create'}),changes,use('Edit',body,'b'),result(patch,'b'),changes],
    [use('Edit',body),result(patch),changes,use('Write',body,'b'),result({type:'create'},'b'),changes],
    [use('Edit',{file_path:'  \n### **변경**\nsecond'}),result(patch),changes],
    [use('Write',{path:'🚀'.repeat(160),content:'가\n'.repeat(800)}),result({type:'create'}),changes],
  ];
  for (const name of tools) {
    for (const [failed,declined] of [[false,false],[true,false],[false,true],[true,true]]) {
      rows.push([start(name),['tick',4],use(name,body),['tick',15],result(patch,'a','error\nbody',failed,declined),changes]);
    }
    for (const input of [{},body,{file_path:'',notebook_path:'unused'},{notebook_path:'notebook'},{path:'legacy'}]) {
      rows.push([use(name,input,'x','note'),result(undefined,'x','fallback'),changes]);
    }
  }
  for (const text of ['', '\n','x','x\n','x\n\n','a\r\nb\r\n','👋\n가\n','가'.repeat(2200)]) {
    rows.push([use('Write',{file_path:'made',content:text}),result({originalFile:null}),changes]);
  }
  for (const [windows,folder,paths] of [
    [false,'/work/plan',['/work/plan/f','/work/plan','/work/plan/../out','/work/plan-alt/f','plan/./a','plan//b','plan/a/../b','plan\\x','/work/plan/경로']],
    [false,'/',['/','/x','/../../a']],
    [true,'C:\\work\\plan',['C:\\work\\plan\\f','C:/work/plan/a','c:/work/plan/a','C:/work/plan','C:/work/plan2/x','D:/work/plan/x','plan\\z','plan/a/../b','\\work\\plan\\x','C:plan\\x','C:/work/plan/../x']],
    [true,'\\\\host\\share',['\\\\host\\share','//host/share/f','\\\\host\\share2\\f','//host/share/../../f']],
    [true,'C:\\',['C:/','C:/a','D:/a']],
  ]) {
    for (const file_path of paths) {
      rows.push(planned(windows,folder,[start('Write'),use('Write',{file_path}),result(created),changes]));
    }
    for (const name of tools) {
      rows.push(planned(windows,folder,[use(name,{file_path:paths[0]}),result(patch,'a','denied',true),changes]));
      rows.push(planned(windows,folder,[use(name,{file_path:paths[0]}),result(patch),changes]));
    }
  }
  const many = [];
  for (let i=0;i<203;i++) {
    const id = 'k'+i;
    many.push(use('Edit',{file_path:'f'+i},id),result(patch,id));
    if (i===100) many.push(changes);
  }
  rows.push([...many,changes,use('Edit',{file_path:'f1'},'end'),result(patch,'end'),changes]);
  return rows;
}
