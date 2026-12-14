// Exercise the archived MemoryGate class. No process, wall clock or OS timer is used.
const flush = () => new Promise(resolve => setImmediate(resolve));
async function replay(load, steps) {
  let now = 0, timer, h, sessions, wake, finished;
  const controllers = new Map();
  const setups = new Map();
  const {MemoryGate} = load('memory-gate', {
    stubs: {
      'node:util':{promisify:()=>()=>{throw Error('unexpected process call')}},
      './exec':{cacheForOneSecond:()=>async()=>()=>h},
    },
    globals:{
      Date:{now:()=>now},
      setTimeout(callback,ms){
        if (timer) throw Error('duplicate scheduled callback');
        timer={due:now+ms,callback,unref(){}};
        return timer;
      },
      clearTimeout(value){ if (timer===value) timer=undefined; },
    },
  });
  const gate = new MemoryGate(id=>sessions.get(id),()=>{wake=true;});
  const results=[];
  for (const step of steps) {
    now=step.now;
    h=step.headroom;
    sessions=new Map(step.sessions.map(s=>[s.id,s]));
    const e=step.event;
    let accepted=null, pending=false;
    wake=false;
    finished=[];
    switch (e.kind) {
      case 'restore': gate.restore(step.sessions); break;
      case 'sync': gate.sync(e.id); break;
      case 'admit': accepted=await gate.admit(sessions.get(e.id),e.spec); break;
      case 'started': gate.started(e.id); break;
      case 'finish': gate.finishPreparation(e.id); break;
      case 'setup': {
        let running=false;
        const completion=Promise.withResolvers();
        const settle=ok=>{
          if (pending) finished.push({ticket:e.ticket,ok});
          else accepted=ok;
        };
        gate.setup(e.key,e.owners,()=>{
          running=true;
          setups.set(e.key,completion);
          settle(true);
          return completion.promise;
        },e.owner).then(()=>{if (!running) settle(false);});
        await flush();
        pending=accepted===null;
        break;
      }
      case 'done': setups.get(e.key).resolve(); break;
      case 'delegate': {
        const ctl=new AbortController();
        controllers.set(e.ticket,ctl);
        if(e.aborted) ctl.abort();
        gate.delegation(e.id,ctl.signal,()=>{pending=true;}).then(ok=>{
          if(pending) finished.push({ticket:e.ticket,ok});
          else accepted=ok;
        });
        break;
      }
      case 'abort': controllers.get(e.ticket).abort(); break;
      case 'tick': {
        if(timer && now>=timer.due){
          const callback=timer.callback;
          timer=undefined;
          await callback();
        }
        break;
      }
      case 'canWake': accepted=gate.canWake(sessions.get(e.id),e.item); break;
      case 'waiting': break;
      case 'cancel': gate.cancelWorkers(); break;
      case 'dispose': gate.dispose(); break;
      default: throw Error('unexpected event');
    }
    await flush();
    results.push({accepted,pending,finished,wake,...gate.waiting(),count:gate.count(),timer:timer?.due??null,closed:gate.closed});
  }
  return results;
}

export default async function cases(load,add) {
  const translated='Waiting for memory';
  const {memoryWait}=load('memory-gate',{stubs:{
    'node:util':{promisify:()=>()=>{}},
    './exec':{cacheForOneSecond:fn=>fn},
    '../../shared/i18n/wire':{wire:key=>({key}),wireKo:()=>translated},
  }});
  add('wait-label',{sessionId:'A',translated},memoryWait('A'));
  const actor={sentFrom:{via:'ai'}};
  const direct={state:'waiting',waitingFor:{memory:true}};
  const queued={...actor,...direct};
  const autoBatch={...actor,state:'waiting',waitingFor:{memory:true,batchId:'Batch'}};
  const userBatch={state:'waiting',waitingFor:{memory:true,batchId:'Batch'}};
  const normal={pressure:'normal',kernel:'normal',limit:2,maximum:4};
  const warn={...normal,pressure:'warn',kernel:'warn'};
  const critical={...normal,pressure:'critical',kernel:'critical',limit:-1};
  const one={...normal,pressure:null,kernel:null,limit:1};
  const base=[{id:'A',queue:[]},{id:'B',queue:[]}];
  const waiting=[{id:'A',queue:[queued]},{id:'B',queue:[direct]}];
  const batch=[{id:'A',queue:[autoBatch,userBatch]}];
  const child=[{id:'A',parent:{id:'p'},queue:[direct]}];
  const indirect=[{id:'A',queue:[{state:'waiting',waitingFor:{batchId:'other'}},queued]}];
  const step=(t,event,headroom=normal,sessions=base)=>({
    now:1790000000000+t,headroom,sessions,event:typeof event==='string'?{kind:event}:event,
  });
  const job=(ticket,id='A',aborted=false)=>({kind:'delegate',id,ticket,aborted});
  const admit=(id,spec=actor)=>({kind:'admit',id,spec});
  const setup=(ticket,key,owner,owners=['gone','B'])=>({kind:'setup',ticket,key,owner,owners});
  const done=key=>({kind:'done',key});
  const canWake=(id,item)=>({kind:'canWake',id,item});
  const many=Array.from({length:10000},(_,i)=>({id:'D'+i,queue:[]}));
  const examples={
    'restore-empty-10000':[step(0,'restore',normal,many)],
    'restore-bulk-and-remove':[
      step(0,'restore',normal,many.slice(0,1000).map(s=>({...s,queue:[queued]}))),
      step(1,'restore',normal,many.slice(0,1000).map((s,i)=>i%2?s:{...s,queue:[direct]})),
      step(2,'restore',normal,many.slice(0,1000)),
    ],
    'restore-replaces-last-waiter':[
      step(0,'restore',warn,[waiting[0]]),step(1000,'restore',warn,[base[0],waiting[1]]),
      step(4000,'tick',warn,[waiting[1]]),step(5000,'tick',warn,[waiting[1]]),
    ],
    'empty-message':[step(0,admit('A',{requestSource:{message:''}}),warn)],
    'restore-sync-prune':[
      step(0,'restore',warn,waiting),step(20,{kind:'sync',id:'B'},warn,waiting),
      step(2000,'tick',warn,waiting),step(4000,'tick',warn,waiting),
      step(4100,{kind:'sync',id:'B'},warn,[waiting[0]]),step(4200,'waiting',warn,[]),
    ],
    'batch-and-expiry':[
      step(0,'restore',normal,batch),step(100,canWake('A',autoBatch),warn,batch),
      step(4000,'tick',warn,batch),step(4999,canWake('A',autoBatch),critical,batch),
      step(5000,canWake('A',autoBatch),warn,batch),step(8000,'tick',critical,batch),
      step(8200,canWake('A',autoBatch),normal,batch),
    ],
    'child-is-indirect':[
      step(0,'restore',normal,child),step(1,admit('A',{}),warn,child),
      step(4000,'tick',warn,child),step(4100,canWake('A',direct),warn,child),
    ],
    'first-waiting-only':[
      step(0,'restore',normal,indirect),step(4000,'tick',normal,indirect),
      step(8000,'tick',normal,[waiting[0]]),step(12000,'tick',warn,[waiting[0]]),
    ],
    'reservation-and-expiry':[
      step(0,admit('A'),one),step(1,admit('B'),one),step(2,{kind:'started',id:'B'}),
      step(3,{kind:'started',id:'A'}),step(4,{kind:'finish',id:'A'}),
      step(12002,admit('B'),one),step(12003,admit('B'),one),step(12004,{kind:'finish',id:'B'}),
      step(12005,'started'),step(24005,'waiting'),
    ],
    'admit-direct-recovery':[
      step(0,admit('A',{}),warn),step(1,admit('B',{recovery:true}),warn),
      step(2,admit('A',{fromQueue:[actor,{}]}),warn),step(3,admit('B',{fromQueue:[actor]}),warn),
      step(4,admit('A',{}),critical),step(5,admit('A',{fromQueue:[]}),normal),
      step(6,{kind:'finish',id:'A'},normal,waiting),
    ],
    'worker-order-and-capacity':[
      step(0,job(1),warn),step(1,job(2),warn),step(2,job(3,'B'),critical),
      step(4000,'tick',one),step(8000,'tick',one),step(12000,'tick',one),
      step(16000,'tick',normal),step(16001,job(4),normal),
    ],
    'worker-abort-and-vanish':[
      step(0,job(1,'gone')),step(1,job(2,'A',true)),step(2,job(3),warn),
      step(3,job(4,'B'),warn),step(4,{kind:'abort',ticket:3}),
      step(4002,'tick',normal,[base[0]]),step(4003,job(5),normal),
    ],
    'setup-inherits-or-waits':[
      step(0,admit('A'),one),step(1,setup(1,'K1','A'),critical),step(2,setup(2,'K2','A'),one),
      step(3,done('K1')),step(4002,'tick',one,[]),step(4003,done('K2')),
      step(4004,setup(3,'K3',undefined,[]),one),step(4005,done('K3')),
    ],
    'cancel-preserves-queue':[
      step(0,'restore',normal,waiting),step(1,job(1),warn,waiting),step(2,setup(2,'S'),warn,waiting),
      step(3,'cancel',normal,waiting),step(4000,'tick',warn,waiting),step(4010,'dispose',normal,waiting),
    ],
    'dispose-and-reject':[
      step(0,job(1),warn),step(1,job(2,'B'),warn),step(2,'dispose'),step(3,admit('A',{})),
      step(4,job(3)),step(5,setup(4,'K')),step(4000,'tick'),
    ],
  };
  for(const [name,steps] of Object.entries(examples)) add(name,steps,await replay(load,steps));
}
