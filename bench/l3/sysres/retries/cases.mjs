// Feed the parser outcomes to each Rust/Pruv policy. Expand the very same IDs and
// errors into command and sysfs replies for the archived TypeScript readers.
import { posix as path } from 'node:path';
const epoch=1790000000000;
const event=(ms,ids=[],opts={})=>({
  at:epoch+ms,ids,apps:false,arm:true,reset:false,failure:false,
  system:true,nodes:[],incomplete:false,...opts
});
const down={failure:true};
const clear={reset:true};
const apps={apps:true};
const a='0x00000000_0x000000ab', b='0x00000000_0x000000cd';
const x={card:'card0',link:'../../gpu/x'}, y={card:'card10',link:'../../gpu/y'};
const cards=(ms,nodes,opts={})=>event(ms,[],{nodes,...opts});
const fixtures=[
  ['apple','retry',[event(0),event(14999,['0x1']),event(15000,['0x1']),event(16000,[],down),event(16001,['0x2'],clear)]],
  ['apple','identity',[event(0,['0xa','0xb']),event(4,['0xb','0xa']),event(5,['0xb','0xc']),
    event(86400004,['0xb','0xc']),event(86400005,['0xc','0xb'])]],
  ['apple','intel',[event(0,['0xa'],{arm:false})]],
  ['nvidia','separate',[event(0,[],down),event(1,[],apps),event(2,[],{...apps,...down}),
    event(59999,['A']),event(60000,['A']),event(60001,[],{...apps,...clear}),event(60002,[],apps)]],
  ['nvidia','topology',[event(0,['A','B']),event(8,['B','A']),event(10,['B']),event(11,[]),
    event(12,['B'],clear),event(13,[],down),event(14,['B'],clear)]],
  ['windows','reuse',[event(0,[a,b]),event(3999,[a]),event(4000,[b,a]),event(8000,[b]),event(8001,[b],clear)]],
  ['windows','empty',[event(0,[a]),event(4000),event(33999,[a]),event(34000,[a])]],
  ['windows','failure',[event(0,[],down),event(29999,[a]),event(30000,[b]),event(34000,[],down),event(34001,[a],clear)]],
  ['amd','topology',[cards(0,[x,y]),cards(1,[y,x]),cards(2,[{...x,link:'../../gpu/z'},y]),cards(3,[y]),
    cards(4,[y],{system:false}),cards(5,[y]),cards(6,[y],clear)]],
  ['amd','expiry',[cards(0,[x],{incomplete:true}),cards(29999,[x]),cards(30000,[x]),
    cards(86429999,[x]),cards(86430000,[x])]]
];

export default async function cases(load, add){
  for(const [vendor,name,steps] of fixtures){
    let current,probe,inventory,invalidations;
    const globals={Date:class extends Date{static now(){return current.at;}}};
    const hardware={...load('hardware'),hardwareCache:()=>({
      invalidate(){invalidations++;},
      async get(){inventory=true;return new Map();}
    })};
    const runCommand=async()=>{
      probe=true;
      if(current.failure)return null;
      if(vendor==='apple')return current.ids.map(id=>
        `+-o Graphics <id ${id}, active>\n "model" = "GPU"\n "PerformanceStatistics" = {"Device Utilization %"=20}\n`).join('');
      if(vendor==='windows')return current.ids.map(id=>'M;luid_'+id+';10').join('\n');
      return current.ids.map(id=>id+',20,15').join('\n');
    };
    const fs={
      readdir:async()=>current.nodes.map(n=>n.card),
      readlink:async p=>current.nodes.find(n=>n.card===p.split('/').at(-2)).link,
      readFile:async p=>{
        if(p.endsWith('/vendor')){probe=true;return '0x1002';}
        if(current.incomplete && p.endsWith('/mem_info_vram_total'))throw Error('Unavailable');
        return '10';
      }
    };
    const stubs={'./hardware':hardware,'./exec':{runCommand},'node:path':path,'node:fs/promises':fs,
      '../windows-system':{systemPowerShellPath:()=>'powershell.exe'}};
    const expose={
      apple:['inspect:()=>({hardware:hardwareAt,retry:retryAt,names})'],
      nvidia:['deviceRetry','appsRetry'],
      windows:['inspect:()=>({last:last?.at??null,retry:retryAt})'],
      amd:['expiry:()=>inventory?.expiresAt??0']
    }[vendor];
    const api=load('gpu-'+(vendor==='apple'?'mac':vendor),{
      arch:steps[0].arm?'arm64':'x64',globals,stubs,expose
    });
    const results=[];
    for(current of steps){
      probe=false;inventory=false;invalidations=0;
      switch(vendor){
        case 'apple':{
          if(current.reset)api.invalidateAppleHardware();
          const before=api.inspect().names;
          await api.readAppleGpus();
          const {hardware,retry,names}=api.inspect();
          results.push({probe,reload:before!==names,retry,hardware});
          break;
        }
        case 'nvidia':{
          if(current.reset)api.invalidateNvidiaHardware();
          await (current.apps?api.readNvidiaApps():api.readNvidiaGpus());
          results.push({probe,invalidations,inventory,retry:api.deviceRetry.at,appsRetry:api.appsRetry.at});
          break;
        }
        case 'windows':{
          if(current.reset)api.invalidateWindowsHardware();
          await api.readWindowsGpus(false);
          results.push({probe,invalidations,inventory,...api.inspect()});
          break;
        }
        case 'amd':{
          if(current.reset)api.invalidateAmdHardware();
          await api.readAmdGpus(current.system?'/sys':'/synthetic');
          results.push({reload:probe,expires:api.expiry()});
          break;
        }
      }
    }
    add(vendor+'-'+name,{vendor,steps},results);
  }
}
