import {cases as starts, engines, states, now} from '../startaccount/generator.mjs';
const base = starts().next().value.accounts[0].info;
const limits = base.limits, w = limits.windows[0];
const iso = delta => new Date(now + delta).toISOString();
const min = Number.MIN_SAFE_INTEGER;
export const transitions = [
  ['utc',min,0],['Etc/UTC',min,0],['GMT',min,0],['Asia/Seoul',min,540],['Asia/Kolkata',min,330],
  ['America/New_York',min,-300],['America/New_York',Date.UTC(2026,2,8,7),-240],
  ['America/New_York',Date.UTC(2026,10,1,6),-300],
];
const long = '가'.repeat(39)+'😀'.repeat(2048);
const grok = 'rolling 24-hour window (actual/limit): 101.5 / 100';
const quota = '팀\tFive hour limit\t49.99%\t2024-02-29T00:00:00.123+09:30';
const session = 'Current session: 12.34% used · Resets 3pm';
const entry = {usedPercent:12.35,windowDurationMins:300,resetsAt:1790000000};
const item = {status:'available',resetType:'codexRateLimits',expiresAt:1790000000};
const full = {primary:entry,secondary:{...entry,usedPercent:100,windowDurationMins:10080,resetsAt:1791234567890},
  credits:{hasCredits:true,unlimited:false,balance:' -001.20 '},
  rateLimitResetCredits:{availableCount:3,credits:[item,{...item,expiresAt:1720000000}]},
  config:{creditUsagePercent:13.75,currentPeriod:{type:'USAGE_PERIOD_TYPE_MONTHLY',end:iso(12345)}},
  five_hour:{utilization:0.4515,resetsAt:1790000000},SEVEN_DAY_oPUS:{utilization:1,resetsAt:1791234567890}};

export function* cases() {
  for(const text of ['',long,' ', 'Jan 12026 1pm','Jan 012026 1pm','12am','12PM','00:00','13pm','0 am','23:60','24','2:00am (Bad/Zone)',
    'Sept. 1st, 2026 at 1pm','January 1, 4:15 AM','Feb 29 2025 14','may 5th 11 pm (utc)',
    'Reset Sep 30 at 6pm (Asia/Seoul)','9:20am (Asia/Seoul)','Resets 3 ( )',
    'Feb 30 2024 22:00','Dec 0 at 10','Oct 32 12am','Mar 8 2026 2:30am (America/New_York)',
    'Nov 1 2026 1:30 am (America/New_York)','12:00 (Asia/Kolkata)','junk','1pm ()','7:30 (UTC) trailing',
    session,session.repeat(3),('bad\r\n'+session+'\r\n').repeat(18),
    'Current week (all  models): 12% used • Dec 20th 1pm\nCurrent week(모델): 0.05% USED | 몰라',
    'Current week ('+long+'): 1000% used | '+'x'.repeat(119)+'😀x',
    'Current session: 1001% used\nCurrent week (a): .5% used\nCurrent session: 1% used |',
    grok,'(ACTUAL/LIMIT):0/10 Rolling\t999-hour window',grok.replace('100','0'),grok.replace('24','0'),
    grok.replace('24','1000'),grok.replace('101.5','3'.repeat(400)),grok.split(' (')[0],grok.slice(23),
    quota,quota+'\r\nA\tweekly limit (all)\t0%\tbad', (quota+'\n').repeat(13),
    long+'\tWeekly limit\t100%\t2026-04-01','\tx\t50%','a\tweekly limits\t1%','g\tweekly limit\t101%',
    'a\tweekly limit\t3.%','g\tweekly limit\t0001%','g\tweekly limit\t50%\twrong']) yield ['T',now,text];
  for(const text of ['Jan 12026 3pm','Dec 31 9999 11pm (America/New_York)',
      ...['9999-12-31T24:00:00Z','0000-01-01T00:00:00+01:00'].map(t=>'group\tWeekly limit\t20%\t'+t)])
    yield ['T',now,text];
  for(const end of ['9999-12-31T24:00:00Z','9999-12-31T23:59:59-09:00','0000-01-01T00:00:00+01:00'])
    yield ['E',now,{config:{creditUsagePercent:-0,currentPeriod:{type:'DAILY',end}}}];
  yield ['E',now,{primary:{usedPercent:-0},secondary:{usedPercent:0},five_hour:{utilization:-0}}];
  for(const m of 'Jan February mar Apr may June July August Sept Oct November Dec'.split(' '))
    for(const z of ['', ' (Asia/Seoul)',' (UTC)',' (Asia/Kolkata)'])
      for(const h of [0,1,12,23,24]) {
        const s=m+' 12 at '+h+':00'+z;
        yield ['T',Date.UTC(2026,11,14),s];
        yield ['T',now,'Current session: 3% used | '+s];
      }
  for(const n of [0,1,3600000,86400000,1672531200000])yield ['T',n,'12am'];
  for(const value of [full,{},null,[],true,'old', {primary:entry}, {credits:{hasCredits:false}},
    {rateLimitResetCredits:{availableCount:0,credits:null}}, {config:{creditUsagePercent:0}},
    Object.fromEntries(Array.from({length:17},(_,i)=>['five_hour_A'+i,{utilization:i/2}]))])yield ['E',now,value];
  const values = [undefined,null,{},[],false,true,'1','',-1,0,0.15,1,9.9999,10,10.1,100,1000,1000.1,
    1e11,1e11+1,1e14-1,1e14,Number.MAX_SAFE_INTEGER,2**53,1e300];
  for(const x of values) {
    for(const v of [
      {primary:x,secondary:{usedPercent:x},five_hour:{utilization:x},seven_day:x,credits:x,config:x,rateLimitResetCredits:x},
      {primary:{...entry,resetsAt:x,windowDurationMins:x},seven_day_9AB:{utilization:1,resetsAt:x},
       credits:{hasCredits:x,unlimited:true},config:{creditUsagePercent:x},rateLimitResetCredits:{availableCount:x,credits:[]}},
      {credits:{hasCredits:true,unlimited:x},config:{creditUsagePercent:10,currentPeriod:{type:x,end:x}},
       rateLimitResetCredits:{availableCount:1,credits:[x,{...item,expiresAt:x},{...item,status:'used',expiresAt:1},{...item,resetType:'other',expiresAt:2}]}}
    ])yield ['E',now,v];
  }
  for(const balance of ['-1.23','-.1','.0','0.','+1','1e3','0','01','1'.repeat(40),'1'.repeat(41),'\uFEFF1.2\u00A0','한글',long,...values])
    yield ['E',now,{credits:{...full.credits,balance}}];
  for(const type of ['WEEKLY','DAILY','MONTHLY','','USAGE_PERIOD_TYPE_DAILY',long,'other'])
    for(const end of [iso(0),'2026-02-30','bad','2026-10-02T12:13:14-03:30',null,'0','01','12','13','32','50','99','009','0000','2026-10','2026-10-10t10:00z','2026-10-10 12:00:00','2026-10-10T02:03:04.1+1400','2026-10-10T02:03:04.1234Z','2025-10-23T24:00:00.0001Z',' 2025-01-01T00:00:00Z'])yield ['E',now,{config:{creditUsagePercent:100,currentPeriod:{type,end}}}];
  for(const suffix of ['_','_x','_a_a','_가','_A2','_'+'A'.repeat(40),'_'+'z'.repeat(41),'X'])
    yield ['E',now,{['five_hour'+suffix]:{utilization:.5}}];

  const request = {...w,id:'grok-free',minutes:1,usedPercent:100};
  const live = {...limits,windows:[request,w]};
  for(const windows of [[request,w,request,{...w,id:'secondary'},request],[w,request,w], [request,request], [w,w]])
    yield ['L',now,{engine:'grok',info:{...base,limits:{...limits,windows}},windows:[]}];
  const snapshots=[undefined,{windows:[]},limits,live,{windows:[{id:'primary',usedPercent:0,checkedAt:iso(0)}]},
    ...[-60001,-60000,-59999,0].flatMap(t=>[20,100,101].map(usedPercent=>({windows:[{...request,usedPercent,checkedAt:iso(t)}]}))),
    ...[undefined,0,-1,Number.MAX_SAFE_INTEGER].map(minutes=>({windows:[{...request,minutes}]})),
    {windows:[{...request,checkedAt:'bad'}]}, {windows:[{...request,checkedAt:iso(-60000)},request]}];
  const incoming=[[],[w],[{...w,scope:'oPus'}],[request],[{...w,scope:'다른 모델'}],[w,w],Array(14).fill(w)];
  const resets=[undefined,'','bad',iso(-1),iso(0),iso(1),iso(172800000),iso(172800001),'2026-12-14T01:02:04Z'];
  let n=0;
  for(const state of states) for(const limitResetsAt of resets) for(const l of snapshots) for(const engine of ['codex',engines[1]]) {
    const info={...base,state,limitResetsAt,limits:l};
    yield ['L',now,{info,engine,previous:n%3?undefined:live,windows:incoming[n%incoming.length],
      credits:n%4?undefined:limits.credits,reset:n%5?undefined:limits.resetCredits}];
    n++;
  }
  for(const c of [undefined,{hasCredits:false,unlimited:false},{hasCredits:false,unlimited:true},{hasCredits:true,unlimited:false}])
    yield ['L',now,{engine:'codex',info:{...base,state:'usage-limit',limits:{...live,credits:c}},windows:[]}];
}
