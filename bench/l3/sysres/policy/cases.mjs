export default async function cases(load, add){
  const gib=2**30;
  const inputs=[
    ['darwin','1\n'],['darwin','2'],['darwin','4'],['darwin',''],['linux','','MemAvailable:  524288 kB','full avg10=0.00 avg60=3.30 avg300=1 total=55'],
    ['linux','','MemAvailable:\t9630000 kB','some avg10=10.0 avg60=0.5 avg300=0.0 total=200\nfull avg10=0.99 avg60=0 avg300=0 total=400'],
    ['linux','','MemAvailable: 7540000 kB','full avg10=5.00'],['linux','','MemFree: 0 kB','some avg10=1.2'],
    ['linux','','MemAvailable: 11234567 kB','full avg10=1.00'],['win32','','','',200000],['win32','','','',6000000],['win32'],['other'],
    ['linux','','MemAvailable: 2097152 kB','full avg10=0.00',null,{info:'MemAvailable: 8388608 kB'}],
    ['linux','','MemAvailable: 2097152 kB','full avg10=0.00',null,{psi:'full avg10=8.00'}],
    ['darwin','', '', '',null,{level:'4'}],['win32','','','',128,{swap:8*1024*1024}]
  ];
  const requests=[{}, {autoContinue:true}, {sentFrom:{via:'local',scheduled:true}}, {sentFrom:{via:'remote',ai:true}},
    {sentFrom:{via:'ai'}},{aiWritten:true},{execution:{}},{requestSource:{message:'x'}},{continuation:{}},{delivery:{}},{parent:{}},{requestSource:{message:""}},{requestSource:{message:" "}}];
  for(const [i,[platform,level='',info='',psi='',swap=null,change={}]] of inputs.entries()){
    for(const [j,request] of requests.entries()){
      const total=16*gib, available=[0.3,2,7,15][j%4]*gib, next=j%2?available:9*gib, count=change.info?0:j%5,closed=j===9;
      const first={level,info,psi,swap,physical:8*1024*1024,total,available};
      const second={...first,available:next,...change};
      let retry=false;
      const sample=()=>retry?second:first;
      const current=()=>sample().available;
      const stubs={
        'node:os':{freemem:current,totalmem:()=>sample().total},
        'node:util':{promisify:()=>async()=>({stdout:sample().level})},
        'node:fs/promises':{readFile:async p=>p==='/proc/meminfo'?sample().info:sample().psi},
        'node:timers/promises':{setTimeout:async ms=>{if(ms!==500)throw Error();retry=true}},
        './exec':load('exec')
      };
      const {MemoryGate,directMessage,readHeadroom}=load('memory-gate',{platform,stubs,
        expose:['directMessage','readHeadroom'],process:{availableMemory:current,
          getSystemMemoryInfo:()=>({free:sample().physical,swapFree:sample().swap})}});
      const gate=new MemoryGate(()=>{},()=>{});
      gate.closed=closed;
      gate.starts=Array(count).fill(1790000000000);
      const direct=directMessage(request,request);
      const h=await (await readHeadroom())(direct,direct?0:count);
      add(platform+'-'+i+'-'+j,{platform,first,second,request,count,closed},
        {h,direct,retry,ready:gate.ready(h,direct)});
    }
  }
}
