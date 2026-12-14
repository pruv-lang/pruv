const stamp='Sat Nov 7 10:02:03 2026';
const old='Sat Nov 7 10:00:00 2026';
const ps=(pid,ppid,time=stamp)=>`${pid} ${ppid} 1 3.15 ${pid*2} ${time}`;
const stat=(pid,user=1)=>`${pid} (name with ) spaces) S 1 2 3 4 5 6 7 8 9 10 ${user} 2 13 14 15 16 17 18 ${pid+100} 20`;
const root=(pid,owner,startId=null)=>({token:pid,pid,owner,startId,engine:'sample',startedAtMs:1790000000000,groupLeader:true});
const worker=(pid,startedAt,task='\n   task A  \n other')=>({sessionId:'s',delegationId:'job-'+pid,task,pid,startedAt});
const rows=[[1,1],[2,1],[3,2],[4,3],[5,2],[6,1],[7,0],[8,7],[9,0],[10,0],[11,0],[12,0]];
const standard={
  platform:'darwin',pid:2,ppid:1,desktop:true,pressure:'warn',vendors:['nvidia','apple'],
  text:rows.map(([p,q])=>ps(p,q)).join('\n'),
  workers:[worker(3,stamp),worker(4),worker(100),worker(5,'unparseable')],
  roots:[root(7,'s'),root(6,'s',stamp),root(8,'busy'),root(9,'missing'),root(10,'other',old),root(11,'other')],
  sessions:[{id:'other',title:'Other',running:true},{id:'s',title:'Session',running:false},{id:'busy',title:'Busy',running:false}],
  apps:[{pid:3,name:'owned',memory:200},{pid:9,name:'external',memory:80},{pid:10,name:'unknown',memory:null},
    {pid:65,name:'off table',memory:0},{pid:1,name:'parent',memory:120}],
  models:[{name:'model one',baseUrl:'http://localhost:11434',size:12345,sizeVram:2345},
    {name:'model two',baseUrl:'http://localhost:11435',size:50,sizeVram:120}],
  reads:[],amd:[],now:1790000000000,
};

async function run(load,frames){
  const answers=[];
  let frame,trace;
  const platform=frames[0].platform;
  const processes=load('processes',{platform,stubs:{
    './exec':{runCommand:async()=>frame.text},
    '../windows-system':{systemPowerShellPath:()=> 'powershell'},
    'node:fs/promises':{readFile:async path=>{
      const pid=Number(path.split('/')[2]);
      trace.statQueries.push(pid);
      const file=frame.reads[frame.pids.indexOf(pid)];
      if (!file || file.error) throw Object.assign(new Error(),{code:file?.error??'EPERM'});
      return file.text;
    }},
  }});
  for (frame of frames) {
    trace={statQueries:[],amdQueries:[],nvidiaRequested:false,amdRequested:false,leftoversRequested:false};
    const detail=load('detail',{platform,now:frame.now,process:{pid:frame.pid,ppid:frame.ppid,parentPort:frame.desktop?{}:undefined},stubs:{
      './processes':processes,'./owners':{liveEngineRoots:()=>frame.roots,endedEngineRoots:()=>[]},
      './disks':{readDisks:async()=>[]},'./local-model':{loadedOllamaModels:async()=>frame.models},
      './gpu-nvidia':{readNvidiaApps:async()=>{trace.nvidiaRequested=true;return frame.apps;}},
      './gpu-amd':{readAmdProcessVram:async pids=>{
        trace.amdRequested=true; trace.amdQueries=pids;
        return new Map(pids.map(pid=>[pid,new Map((frame.amd[frame.pids.indexOf(pid)]??[]).map(({key,vram})=>[key,vram]))]));
      }},
      './leftovers':{selectLeftovers:()=>{trace.leftoversRequested=true;return [];},summarizeLeftovers:()=>({count:0,memory:0})},
    }});
    const result=await detail.readDetail({
      at:frame.now,platform,cpuPercent:4.5,cpuCores:8,memoryUsed:200,memoryTotal:1000,memoryPressure:frame.pressure,
      gpus:frame.vendors.map(vendor=>({vendor,name:'synthetic',busyPercent:10,memoryUsed:11,memoryTotal:100,unified:false})),
      gpuKnown:!!frame.vendors.length,diskFree:10,diskTotal:20,
    },{session:id=>frame.sessions.find(s=>s.id===id),delegationWorkers:()=>frame.workers,localProviders:()=>null});
    answers.push({...trace,rows:result.rows});
  }
  return answers;
}

export default async function cases(load,add){
  const proc=load('processes');
  for (const [name,root,lines] of [
    ['absent',100,[ps(1,1)]],['cycle',1,[ps(1,2),ps(2,3),ps(3,1),ps(4,2)]],
    ['reuse',2,[ps(2,1),ps(3,2,old),ps(4,3),ps(5,2,'unknown'),ps(6,5,old)]],
    ['breadth',1,[ps(1,1),ps(5,2),ps(6,3),ps(3,1),ps(2,1),ps(10,1)]],
    ['empty',1,[]],
  ]) {
    const text=lines.join('\n');
    const table=proc.parsePs(text);
    const tree=proc.subtreeOf(root,new Map(table.map(r=>[r.pid,r])),proc.childIndex(table));
    add('tree-'+name,{root,text},tree.map(r=>r.pid));
  }
  const scenario=async (key,...parts)=>{
    const frames=parts.map(part=>({...standard,...part}));
    add('detail-'+key,{frames},await run(load,frames));
  };
  await scenario('overlap',{});
  await scenario('private',{pressure:null,desktop:false});
  await scenario('empty',{text:'',vendors:[],models:[]});
  await scenario('missing',{text:null});
  await scenario('nongpu',{vendors:['apple'],pressure:'normal'});
  await scenario('titles',{workers:[worker(3,'',' \n  '+('가🐚').repeat(50)),worker(5,undefined,'  \n  ')]});
  await scenario('split-surrogate',{workers:[worker(3,'','x'.repeat(119)+'🐚')]});
  await scenario('noowner',{roots:[root(7,null),root(5,''),root(8,'other'),root(78,'s'),root(1,'s')]});
  await scenario('windows',{platform:'win32',text:rows.map(([p,q])=>`${p},${q},${p*1024},638000000000000000,${p===4?'':15}`).join('\r\n'),
    roots:[root(7,'s'),root(8,'other')],workers:[worker(3,'638000000010000000'),worker(5,'638000000010000128')],vendors:['windows','nvidia'],pressure:'critical'});
  const linux={
    platform:'linux',pids:rows.map(([pid])=>pid),vendors:['amd','nvidia'],workers:[worker(3,'103'),worker(5),worker(3,'103'),worker(4,'104')],
    roots:[root(7,'s','107'),root(7,'s'),root(6,'s'),root(10,'other','11'),root(11,'other')],
    amd:rows.map(([pid])=>[{key:'shared',vram:200},{key:'client'+pid,vram:pid*10}]),
  };
  const reads=(user)=>rows.map(([pid])=>({text:stat(pid,user),error:''}));
  const mixed=reads(4);
  mixed[3]={text:null,error:'ENOENT'};
  mixed[4]={text:null,error:'ESRCH'};
  mixed[5]={text:null,error:'EPERM'};
  mixed[6]={text:'malformed',error:''};
  await scenario('linux',{...linux,reads:reads(1)},{...linux,reads:reads(78),now:standard.now+800},
    {...linux,reads:mixed,now:standard.now+1700});
  const reversed=[...rows].reverse();
  await scenario('linux-reversed',{...linux,pids:reversed.map(([pid])=>pid),reads:reads(2).reverse(),
    amd:[...linux.amd].reverse(),text:reversed.map(([p,q])=>ps(p,q)).join('\n')});
  await scenario('linux-unreadable',{...linux,reads:rows.map(()=>({text:null,error:'EPERM'}))});
  await scenario('linux-missing',{...linux,text:null});
  const pids=Array.from({length:69},(_,i)=>i+1);
  await scenario('amd-cap',{...linux,pids,workers:[],roots:[],models:[],apps:[],text:pids.map(pid=>ps(pid,1)).join('\n'),
    reads:pids.map(pid=>({text:stat(pid),error:''})),amd:pids.map(pid=>[{key:'client'+pid,vram:1}])});
}
