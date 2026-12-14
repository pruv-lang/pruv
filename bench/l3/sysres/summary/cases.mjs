const epoch=1790000000000;
const core=(user,idle,nice=1,sys=4,irq=2)=>({
  model:'Synthetic CPU',speed:2700,times:{user,nice,sys,idle,irq}
});
const gpu=(vendor,name,busyPercent,memoryUsed,memoryTotal)=>({
  vendor,name,busyPercent,memoryUsed,memoryTotal,unified:vendor==='apple'
});
const apple=[gpu('apple','Apple X',15,999,null)];
const nvidia=[gpu('nvidia','Render GPU',63,3150,8000)];
const amd=[gpu('amd','Small',3,112,4000),gpu('amd','Large',64,1234,8000)];
const software=gpu('windows','MICROSOFT Basic Render Driver',98,2400,16000);
const onboard=gpu('windows','Onboard',26.7,100,null);
const windows=[software,gpu('windows','Render GPU',63,3150,8000),onboard];
const defaults={
  directory:'/synthetic',cached:false,resumed:false,cores:[core(100,200),core(300,100)],
  total:10000,available:1400,free:600,
  disk:{blocks:5000,bfree:1450,bavail:1000,bsize:4096},
  apple,nvidia,windows,windowsWithoutNvidia:[software,onboard],amd
};
const step=(ms,override={})=>({...defaults,at:epoch+ms,...override});

export default async function cases(load,add){
  const examples=[
    ['linux-order','linux',[step(0),step(1000,{cores:[core(120,220),core(390,250)],available:1000})]],
    ['linux-empty','linux',[step(0,{cores:[],total:0,available:0,amd:[],nvidia:[],disk:null})]],
    ['linux-tie','linux',[step(0,{amd:[gpu('amd','Tie',63,10,8000),gpu('amd','Unused',null,null,null)]})]],
    ['windows-renderer','win32',[step(0),step(1000,{nvidia:[],free:1100,windows:[software]})]],
    ['windows-fallback','win32',[step(0,{nvidia:[],windows:[software,onboard]})]],
    ['mac-delta','darwin',[step(0),step(1200,{cores:[core(120,230),core(307,104)]}),
      step(2400),step(3600,{cores:[core(80,300),core(250,200)]}),step(4800,{cores:[core(600,120),core(530,110)]})]],
    ['other','freebsd',[step(0,{available:20000})]],
    ['cache','linux',[step(0),step(999,{available:1}),step(1000,{available:100}),
      step(2000,{cached:true,available:3100}),step(2001,{available:3100}),step(2002,{cached:true,directory:'/second',available:6700})]],
    ['ttl','darwin',[step(0),step(86399000,{total:20000}),step(86400000,{total:30000}),
      step(86401000,{total:7000,cores:[core(1000,750)]}),step(86402000,{total:5500,cores:[core(1200,760)]})]],
    ['resume','win32',[step(0),step(1010,{cores:[core(150,340),core(310,102)]}),
      step(1100,{resumed:true,total:16000,cores:[core(180,420),core(330,142)]}),
      step(2110,{cores:[core(181,420),core(340,150)]})]],
  ];
  for (const [name,platform,steps] of examples){
    let now;
    const globals={Date:class extends Date {static now(){return now.at;}}};
    const exec=load('exec',{globals});
    const noop=()=>{};
    const api=load('sample',{platform,globals,expose:['samplerFor'],process:{availableMemory:()=>now.available},stubs:{
      'node:os':{cpus:()=>now.cores,totalmem:()=>now.total,freemem:()=>now.free},
      'node:fs/promises':{statfs:async()=>{if (!now.disk) throw Error('Missing disk'); return now.disk;}},
      '../../shared/requests/system-resources':{RESOURCE_DANGER_PERCENT:90},
      './exec':exec,'./hardware':load('hardware'),
      './gpu-mac':{readAppleGpus:async()=>now.apple,invalidateAppleHardware:noop},
      './gpu-amd':{readAmdGpus:async()=>now.amd,invalidateAmdHardware:noop},
      './gpu-nvidia':{readNvidiaGpus:async()=>now.nvidia,invalidateNvidiaHardware:noop},
      './gpu-windows':{readWindowsGpus:async skip=>skip?now.windowsWithoutNvidia:now.windows,invalidateWindowsHardware:noop}
    }});
    const results=[];
    for(now of steps){
      if(now.resumed) await api.samplerFor(now.directory).refresh();
      results.push(await api.readSummary(now.directory,now.cached));
    }
    add(name,{platform,steps},results);
  }
}
