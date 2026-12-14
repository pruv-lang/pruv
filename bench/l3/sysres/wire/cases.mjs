import {createHash} from 'node:crypto';

export default async function cases(load, add) {
  const oracle = () => load('wire-summary',{stubs:{
    'node:crypto':{createHash}, '../../logic/resource-hardware':load('resource-hardware'),
  }}).resourceSummaryForPeer;
  const apple = {vendor:'apple',name:'Apple GPU',unified:true,memoryTotal:null,busyPercent:10,memoryUsed:11000};
  const card = {vendor:'nvidia',name:'RTX',unified:false,memoryTotal:8589934592,busyPercent:88.4,memoryUsed:4096};
  const other = {vendor:'amd',name:'AMD GPU',unified:false,memoryTotal:4294967296,busyPercent:null,memoryUsed:null};
  const sample = (gpus,overrides={}) => ({
    at:1790000000000,platform:'linux',cpuCores:24,cpuPercent:75.5,memoryTotal:34359738368,
    memoryUsed:120000,memoryPressure:null,diskFree:12345678,diskTotal:321321321,
    gpuKnown:gpus.length>0,gpus,...overrides,
  });
  const stats = sample([card,other]);
  const details = sample([other,card], {
    at:1790000000250, memoryPressure:'warn', cpuPercent:null, diskTotal:null, diskFree:null,
    disks:[{name:'외장',free:1000,total:8000}], memoryWaiting:[{sessionId:'S1',title:'Running'}],
    rows:[
      {kind:'delegation',title:'Waiting for input',sessionId:'S1',delegationId:'D1',running:true,
        processCount:4,cpuPercent:17,memory:23,gpuPercent:0.2,gpuMemory:null},
      {kind:'local-model',title:'mini',provider:'ollama',baseUrl:'http://127.0.0.1:11434',
        modelSize:4096,processCount:0,cpuPercent:null,memory:7,gpuPercent:null,gpuMemory:4089},
    ],leftovers:{count:1,memory:999},
  });
  const complex = sample([
    {...card,name:'🚀'}, {...card,name:'\ue000'}, {...other,name:'문자\t" \n\u0001\u001f\b\r\f\\'},
  ], {platform:'win32'});
  const duplicates = sample([card,{...card,busyPercent:0,memoryUsed:0},other]);
  const empty = sample([],{platform:'other'});
  const mac = sample([apple],{platform:'darwin'});
  const tag = summary => oracle()(summary,'').hardwareTag;
  const recurring = (a,b=a) => [[a,''],[b,tag(a)]];
  for (const [name,sequence] of [
    ['legacy',[[details,undefined]]],
    ['cold-match',[[stats,tag(stats)]]],
    ['hot-reorder',recurring(stats,details)],
    ['hot-stale',[[stats,''],[details,'wrong']]],
    ['duplicate-slots',recurring(duplicates,sample([...duplicates.gpus].reverse()))],
    ['duplicates-replaced',recurring(duplicates,sample([card,other,other]))],
    ['escape-and-js-order',recurring(complex)],
    ['empty',recurring(empty)],
    ['apple',recurring(mac)],
    ['changed-platform',recurring(stats,{...stats,platform:'win32'})],
    ['changed-cpu',recurring(stats,{...stats,cpuCores:12})],
    ['changed-ram',recurring(stats,{...stats,memoryTotal:34359738369})],
    ['changed-vram',recurring(stats,sample([card,{...other,memoryTotal:0}]))],
    ['changed-name',recurring(stats,sample([card,{...other,name:'AMD GPU 2'}]))],
    ['changed-vendor',recurring(stats,sample([card,{...other,vendor:'windows'}]))],
    ['changed-unified',recurring(mac,sample([{...apple,unified:false}],{platform:'darwin'}))],
    ['hot-remove',recurring(stats,sample([other]))],
    ['legacy-between-updates',[[stats,''],[empty,undefined],[details,tag(stats)]]],
  ]) {
    const read=oracle();
    const inputs=sequence.map(([summary,known])=>({summary,known}));
    add(name,inputs,inputs.map(({summary,known})=>read(summary,known)));
  }
}
