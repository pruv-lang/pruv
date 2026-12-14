// No captured sessions or account data. Times and interned IDs are deterministic.
export const sizes = [undefined, 1, 2, 4, 8, 'unlimited'];
export const counters = ['time','delegations','commands','reviews','checks'];
export const origins = ['user','schedule','direct','release'];
export const settings = [undefined, [60,12,2,2,1], [120,24,3,2,1], [480,96,12,10,6],
  [10,1,1,1,1], [1440,999,99,99,99], [27,10,9,8,7]];
export const all = {delegations:1,commands:1,reviews:1,checks:1,retries:4};
const start = {op:'Attach'};
const charge = what => ({op:'Charge',what});
const halt = reason => ({op:'Halt',reason});
const extend = (size,released=false) => ({op:'Extend',size,released});
const raise = size => ({op:'Raise',size});
const run = (change,key,waiting,runs,changed=true,dt=10) =>
  ({op:'Refresh',change,key,waiting,runs,changed,dt});
const running = {가:false};
export function* sessions() {
  for (const [unit,limits] of settings.entries()) for (const origin of origins) for (const size of sizes) {
    yield [unit,[{...start,origin,size},start,charge(all),charge({checks:10000}),extend(2),{op:'Replace',origin}]];
  }
  for (const counter of counters) for (const size of sizes) {
    const hit = counter==='time' ? halt(counter) : charge({[counter]:1,retries:7});
    yield [4,[start,charge(all),hit,charge({}),halt('time'),extend(size,size===2),
      charge({delegations:4,commands:4,reviews:4,checks:4}),halt(counter),{op:'Finish'},
      {op:'Reopen'},charge(all),{op:'Failure'},{op:'Extend'},start]];
  }
  for (const origin of origins) yield [2,[start,halt('commands'),start,{op:'Replace',origin},charge(all)]];
  yield [2,[charge(all),{op:'Reopen'},extend(),{op:'Finish'},start,extend(),{op:'Close',quiet:false},
    {op:'Close',quiet:true},{op:'Reopen'},{op:'Reopen'},raise(1),raise(4),raise(2),raise('unlimited'),raise('unlimited'),raise(8)]];
  for (const stale of ['budget','target']) yield [4,[start,...[charge(all),{op:'Failure'},halt('reviews'),
    extend(),{op:'Finish'},raise(4),{op:'RecordAuto'},{op:'Reopen'}].map(e=>({...e,stale}))]];
  yield [4,[start,charge(all),charge(all),{op:'Failure'}, {op:'Tool',key:'활동🚀',history:[]},
    {op:'Tool',key:'활동🚀',history:['활동🚀']},{op:'Tool',key:'',history:['활동🚀']},
    {op:'Tool',key:'활동🚀',history:[],turn:2}, {op:'Tool',key:'활동🚀',history:[],forget:true}]];
  yield [4,[start, run('Start','가',false,running), run('Start','b',false,{...running,b:false}),
    run('Wait','b',true,{...running,b:true}),run('Wait','b',true,{...running,b:true},false),
    run('Wait','가',true,{가:true,b:true},true,63000),{op:'Close',quiet:true},
    run('End','b',false,{가:true}),run('End','bad',false,{가:true},false),
    run('Wait','가',false,running),{op:'Fire',dt:1000},{op:'Fire',dt:601000},extend(2),
    {...raise(8),dt:1000},raise('unlimited'),{op:'Fire'},run('End','가',false,{},true,60000),{op:'Close',quiet:true}]];
  yield [4,[start,run('Start','가',false,running),run('End','가',false,{},true,600001),
    run('Start','가',false,running),extend(),{op:'Boot'},{op:'Close',quiet:true}]];
  yield [4,[start,run('Start','가',false,running),{op:'Failure',dt:121000},charge(all),charge(all),
    extend('unlimited'),run('End','가',false,{},true,-1000),{op:'Forget'},{op:'Dispose'}]];
  yield [2,[start,{op:'SetCard',actor:2},{op:'StopAuto',actor:2},{op:'StopAuto',actor:2},
    {op:'ClearAuto'},{op:'RecordAuto',record:[1,23,2,22,false]},{op:'StopAuto',actor:2},
    {op:'StopAuto',actor:1,stale:'budget'},{op:'RecordAuto'},halt('reviews'),{op:'StopAuto'}]];
  yield [2,[{op:'Boot',legacy:'halted'},charge(all),extend(),{op:'Close',quiet:true}]];
  yield [2,[{op:'Boot',legacy:'open'},charge(all)]];
  for(const op of ['Forget','Dispose'])yield [2,[start,run('Start','가',false,running),{op,dt:71000},{op:'Boot'}]];
  // Deterministic mixed traffic, including stale refs and simultaneous overages.
  let seed=18831;
  const next=n=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return (seed>>>8)%n;};
  for(let j=0;j<32;j++){
    const seq=[start];
    for(let i=0;i<50;i++){
      const choices=[charge({delegations:next(7),commands:next(3),reviews:next(2),checks:next(2),retries:1}),
        charge(all),extend(sizes[next(6)],!!next(2)),raise(sizes[1+next(5)]),halt(counters[next(5)]),
        {op:'Failure'},{op:'Replace',origin:origins[next(4)]},{op:'Finish'},start];
      seq.push({...choices[next(choices.length)],stale:next(10)===0?'budget':undefined});
    }
    yield [next(settings.length),seq];
  }
}
export function* cards(){
  const old={deliverable:'  결과 🚀 ',done:[' a ','\t한글\n']};
  const full={...old,targets:{confirmed:1,candidate:2,unknown:0,note:' 보존 '},
    verify:['planned','done','skipped'].map(status=>({label:' 검사 '+status+' ',status})),
    conflicts:[' 충돌 '],state:'working'};
  for(const state of ['missing','closed','halted','open'])yield [state,full,true];
  yield ['open',old,false];
  for(const state of ['working','waiting-user','blocked','done','',null,'other'])yield ['open',{...full,state},true];
  const edge=['','  \t\n','\ufeff\u3000a\u00a0','\u0085','x\0y','🚀'.repeat(150),'🚀'.repeat(150)+'a',
    '한'.repeat(300),'한'.repeat(301),'long'.repeat(4096),42,null];
  for(const value of edge) for(const patch of [{deliverable:value},{done:[value]},
    {conflicts:[value]},{targets:{...full.targets,note:value}},{verify:[{label:value,status:'planned'}]}])
    yield ['open',{...full,...patch},true];
  for(const value of [undefined,null,{},-1,1.25,'1',0,199])for(const k of ['confirmed','candidate','unknown'])
    yield ['open',{...full,targets:{...full.targets,[k]:value}},true];
  for(const k of ['done','targets','verify','conflicts']) for(const v of [null,{},[],Array(5).fill('line'),Array(6).fill('line')])
    yield ['open',{...old,[k]:v},false];
  for(const verify of [[null],[{label:'ok',status:'bad'}],Array(5).fill(full.verify[0]),Array(6).fill(full.verify[0])])
    yield ['open',{...full,verify},false];
}
