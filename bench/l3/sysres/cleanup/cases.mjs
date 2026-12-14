export default async function cases(load,add) {
  const stamp='Tue Jan  2 03:04:05 2024', time=Date.parse(stamp+' UTC');
  const root={pid:80,startId:'recorded',owner:'owner',engine:'demo',startedAtMs:time-1000,groupLeader:true,endedAtMs:time+1000};
  const line=pid=>pid+' 1 80 1.2 100 '+stamp;
  const probe=pid=>({pid,term:'sent',alive:'sent',after:stamp,last:'gone',finalStart:''});
  for(const [name,changes] of [
    ['gone',{alive:'gone'}],['denied',{term:'denied'}],['raced',{term:'gone'}],['denied-probe',{alive:'denied'}],
    ['unknown',{after:''}],['reused',{after:'new'}],['escalate',{}],['survived',{last:'sent',finalStart:stamp}],
    ['kill-reused',{last:'sent',finalStart:'other'}],['kill-unknown',{last:'denied'}],
    ['late-only',{},],['old-only',{}],['owner-running',{}],['owner-return',{}],['owner-kill',{}],['root-alive',{}],
    ['root-reused',{}],['self',{}],['live',{}],['missing',{}],['stale',{}],['no-table',{}],['no-starts',{}],
    ['windows',{}],['cap',{}],['mixed',{}],['duplicates',{}],['no-end',{}],['not-leader',{}],['no-start',{}]
  ]){
    const platform=name==='windows'?'win32':'darwin', pid=name==='self'?9000:81;
    const ids=name==='cap'?Array.from({length:202},(_,i)=>81+i):name==='mixed'?[81,82,83,84]:[pid];
    const table=name==='no-table'?null:name==='no-start'?'81 1 80 10 1 invalid':ids.map(line).join('\n')+(name==='root-alive'?'\n'+line(80):'');
    const ended=[{...root}];
    if(name==='late-only')ended[0].endedAtMs=time-3000;
    if(name==='old-only')ended[0].startedAtMs=time+3000;
    if(name==='no-end')delete ended[0].endedAtMs;
    if(name==='not-leader')ended[0].groupLeader=false;
    if(name==='duplicates')ended.push(root);
    const live=name==='live'?[{...root,pid}]:[], free=name==='root-reused'?[]:[80];
    const snapshot=name==='no-starts'?null:name==='missing'?'':name==='stale'?'81 Other':ids.map(i=>i+' '+stamp).join('\n');
    const probes=ids.map(i=>({...probe(i),...changes}));
    if(name==='mixed'){probes[0].term='denied';probes[1].alive='gone';probes[3].last='denied';}
    const running=name==='owner-running'?['owner']:[],atTerm=name==='owner-return'?['owner']:[],atKill=name==='owner-kill'?['owner']:[];
    const term=[],kill=[],waits=[];
    let stage=0,owners=running;
    const proc={pid:9000,kill(id,sig){
      const p=probes.find(x=>x.pid===id);
      if(sig==='SIGTERM')term.push(id);
      if(sig==='SIGKILL'){kill.push(id);return;}
      const state=sig?p.term:stage===1?p.alive:p.last;
      if(state!=='sent')throw {code:state==='gone'?'ESRCH':'EPERM'};
    }};
    const stubs={
      './owners':{liveEngineRoots:()=>live,endedEngineRoots:()=>ended},
      './exec':{runCommand:async(_,args)=>{
        if(args[0]==='-p'){
          const p=probes.find(x=>x.pid===Number(args[1]));
          return stage===1?p.after:p.finalStart;
        }
        if(args[2]==='pid=,lstart='){owners=atTerm;return snapshot;}
        return table;
      }},
      '../process-tree':{sameProcess:async id=>free.includes(id)?'gone':'same'},
      '../../shared/i18n/wire':{wire:x=>x,WireError:Error}
    };
    stubs['./processes']=load('processes',{platform,stubs});
    const left=stubs['./leftovers']=load('leftovers',{platform,process:proc});
    const picked=left.selectLeftovers(stubs['./processes'].parsePs(table??''),ended,live,id=>running.includes(id));
    const globals={setTimeout:(fn,delay)=>{waits.push(delay);stage++;if(stage>2)throw Error('delay');owners=atKill;fn();return {unref(){}};}};
    const c=load('cleanup',{platform,stubs,process:proc,globals});
    const result=await c.cleanupLeftovers(id=>owners.includes(id)).catch(e=>{
      if(e.message!=='wireEngine.local.processTableUnavailable')throw e;
      return null;
    });
    add(name,{platform,table,ended,live,running,atTerm,atKill,free,snapshot,probes},
      {summary:left.summarizeLeftovers(picked),ids:picked.map(x=>x.pid),result,term,kill,grace:waits[0]??null,killWait:waits[1]??null});
  }
}
