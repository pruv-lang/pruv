import { AsyncLocalStorage } from 'node:async_hooks';

export default async function cases(load, add) {
  const parser = load('processes');
  const stamp = 'Sat Nov  7 10:02:03 2026';
  const stat = (start, user, sys) =>
    `17 (spaced ) (name)) S 1 2 3 4 5 6 7 8 9 10 ${user} ${sys} 13 14 15 16 17 18 ${start} 20 21\n`;
  for (const [key,text] of Object.entries({
    spaces:'\uFEFF Sun\u00a0 Feb  29\t10:11:13 2024 \r',
    newyear:'Thu Jan 1 00:00:00 1970',
    rollover:'Sat Apr 31 25:70:93 0007',
    early:'Sat Mar 2 00:00:00 0100',
    short:'Mon Dec  9 2:00:00 2025',
    month:'Sun FEB 09 10:00:01 2026',
    localized:'토 11월 7 10:02:03 2026',
    damaged:'Sat Nov xx 00:00:00 2001',
    empty:'',
  })) add('date-'+key, {op:'date',text}, [parser.normalizeStart(text),parser.parseLstart(text)]);
  for (const [key,platform,text] of [
    ['ps','darwin',`  17 1  5 110.9  65536   ${stamp}\n18\t17\t5\t.4\t0\tThu Jan 1 00:00:00 1970\r\n`],
    ['bad','linux','PID PPID PGID CPU RSS START\n3 2 1 4,1 42 unparsed\n1 2 3 -5 6 x\n7 8 9 .. 42 unknown\n4 6 8 0 42 日 12月'],
    ['empty','linux',''], ['failed','win32',null],
    ['cim','win32',' 17,1,24576,638000000000004999,304\r\n18,17,0,621355968000000000,\r\n'],
    ['old-cim','win32','5,0,12345,0\n42,5,123456789012,638000000000005123'],
    ['bad-cim','win32','1,,3,4\n1,2,3,4,5,6\n1,2,3,4,5.0\n1,2,3,4,0'],
  ]) {
    const mod=load('processes',{platform,stubs:{'../windows-system':{systemPowerShellPath:()=> 'powershell'},
      './exec':{runCommand:async()=>text}}});
    add('table-'+key,{op:'table',platform,text},await mod.readProcessTable());
  }
  for (const [key,text] of Object.entries({spaced:stat(123450,78,12),empty:'',short:'17 (name) S 1',
    bad:stat('?',5,8),infinite:stat(42,'Infinity',0),tabs:stat(65432,100,20).replaceAll(' ','\t')})) {
    add('stat-'+key,{op:'stat',text},parser.parseProcStat(text));
  }
  for (const [platform,recordings] of Object.entries({
    darwin:[stamp,'Sun Nov 7 10:02:03 2026','Sat Nov 7 10:02:04 2026','unknown'],
    linux:['123','124',null],win32:['638000000010000000','638000000010000128','?','0'],
  })) {
    const mod=load('processes',{platform});
    const row={pid:17,ppid:1,pgid:5,cpu:6.5,memory:8192,startText:parser.normalizeStart(stamp),
      start:platform==='win32'?1664403200000:parser.parseLstart(stamp)};
    for (const [n,recorded] of recordings.entries()) {
      const sample={...row};
      if (platform==='linux' && recorded!==null) sample.startId='123';
      add('same-'+platform+'-'+n,{op:'same',platform,row:sample,recorded:recorded??'123'},mod.sameStart(sample,recorded??'123'));
    }
  }
  const frames=[];
  const expected=[];
  let files;
  const linux=load('processes',{stubs:{'node:fs/promises':{readFile:async path=>{
    const read=files.get(path);
    if (read.error) throw Object.assign(new Error(),{code:read.error});
    return read.text;
  }}}});
  for (const [now,start,user,err] of [[1,10,15,''],[501,10,99,''],[1000,10,200,''],
    [1002,10,180,''],[2002,10,12,''],[3002,12,33,''],[3502,12,155,'EACCES'],[4002,12,200,'']]) {
    const text= [17,18,19,20,21].map(pid=>`${pid} 1 17 2.3 8192 ${stamp}`).join('\n');
    const reads=[{text:err?null:stat(start,user,0),error:err},{text:null,error:'ENOENT'},
      {text:null,error:'ESRCH'},{text:'invalid',error:''},{text:null,error:'EPERM'}];
    const rows=linux.parsePs(text);
    files=new Map(rows.map((row,i)=>[`/proc/${row.pid}/stat`,reads[i]]));
    const {stats,gone}=await linux.readLinuxStats(rows);
    linux.applyLinuxCpu(rows,stats,now);
    frames.push({text,now,reads});
    expected.push({rows,gone:[...gone]});
  }
  add('linux-snapshots',{op:'frames',frames},expected);

  function owners(platform,readFile,runCommand) {
    return load('owners',{platform,expose:['readStartId'],stubs:{
      'node:async_hooks':{AsyncLocalStorage},'node:fs/promises':{readFile},'./exec':{runCommand},
    }});
  }
  for (const [key,platform,text] of [
    ['raw','linux',stat('000045',41,42)],['missing','linux',null],['short','linux','17 (name) S'],
    ['spaces','linux',stat(20,3,4).replace(' S ',' S  ')],['darwin','darwin','   '+stamp+' \n'],
    ['blank','darwin','\t '],['cim','win32',null],
  ]) {
    let path;
    const mod=owners(platform,async p=>{path=p; if (text===null) throw new Error(); return text;},async()=>text);
    const id=await mod.readStartId(17);
    add('owner-'+key,{op:'id',platform,text,pid:17},{path,id});
  }

  const spawn=(pid,owner='session',detached=true)=>({op:'spawn',pid,owner,detached,engine:'synthetic'});
  const exit=token=>({op:'exit',token});
  const id=(token,text)=>({op:'id',token,text});
  for (const [key,platform,events] of [
    ['reuse','linux',[spawn(17),spawn(17,'second'),exit(0),id(0,stat(100,1,2)),id(1,stat(101,2,3)),spawn(18,'',false),exit(5),spawn(19,null),exit(7),spawn(null)]],
    ['mac','darwin',[spawn(30),id(0,' '+stamp+' '),spawn(31,'active'),exit(0)]],
    ['win','win32',[spawn(20),exit(0),spawn(21)]],
    ['cap','linux',Array.from({length:202},(_,i)=>[spawn(i+1),exit(i*2)]).flat()],
  ]) {
    const callbacks=new Map(), reads=new Map();
    let token;
    const read=()=>new Promise(resolve=>reads.set(token,resolve));
    const mod=owners(platform,read,read);
    for (const [index,e] of events.entries()) {
      token=index;
      if (e.op==='spawn') {
        const child={pid:e.pid??undefined,once:(_,f)=>callbacks.set(index,f)};
        const call=()=>mod.recordEngineRoot(child,e.engine,e.detached);
        if(e.owner===null) call(); else mod.withRunOwner(e.owner,call);
      } else if (e.op==='exit') callbacks.get(e.token)();
      else { reads.get(e.token)(e.text); await new Promise(resolve=>setImmediate(resolve)); }
    }
    add('owners-'+key,{op:'owners',platform,events,now:1790000000000},
      {live:mod.liveEngineRoots(),ended:mod.endedEngineRoots()});
  }
}
