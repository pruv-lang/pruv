import {posix} from 'node:path';
export default async function cases(load,add) {
  const amd={card:'card2',vendor:'0x1002',product_name:'APU',device:'0x040',
    gpu_busy_percent:'82',mem_info_vram_total:'1024',mem_info_gtt_total:'4000',
    mem_info_vram_used:'32',mem_info_gtt_used:'52'};
  const ioreg='+-o Device <class IOAccelerator, id 0xabc>\n  "model" = "Test Chip"\n  "PerformanceStatistics" = {"Device Utilization %"=104,"In use system memory"=124}';
  const counters='M;luid_0x0_0xab_phys_0;9500\nE;pid_6_luid_0x0_0xbc_phys_0_eng_1_engtype_Copy;33.2';
  const registry='D;171;4318;200000;Discrete\nD;188;8086;15000;Internal';
  const shell='C:\\fixture\\powershell.exe',usage='uuid,50,101\n',inventory='uuid,Demo, Inc.,256';
  for(const [name,platform,changes] of [
    ['mac','darwin',{}],['intel','darwin',{arm:false}],['no-renderer','darwin',{ioreg:''}],
    ['both','linux',{}],['apu','linux',{usage:null}],['no-adapter','linux',{usage:null,cards:[]}],
    ['cim','win32',{usage:null}],['hybrid','win32',{}],['failed','win32',{usage:null,counters:''}],
    ['inventory-failed','linux',{inventory:null}],['apple-failed','darwin',{ioreg:null}],
    ['registry-failed','win32',{registry:null}],['counters-failed','win32',{counters:null}],
    ['all-failed','win32',{usage:null,counters:null,registry:null}],
    ['unsupported','openbsd',{}]
  ]){
    const raw={ioreg,counters,registry,arm:true,cards:[amd],usage,inventory,...changes};
    const calls=[];
    const obs={directory:'/synthetic',at:1790000000000,platform,cores:[{model:'X',speed:2560,times:{user:20,nice:1,sys:2,idle:45,irq:0}}],
      disk:{blocks:200,bsize:4096,bavail:100,bfree:110},total:10000,available:1200,free:500};
    const fs={
      statfs:async()=>obs.disk,readdir:async()=>raw.cards.map(c=>c.card),readlink:async p=>p,
      readFile:async path=>{const c=raw.cards.find(x=>path.includes('/'+x.card+'/'));return c[posix.basename(path)]}
    };
    const stubs={
      'node:path':posix,'node:fs/promises':fs,'node:os':{cpus:()=>obs.cores,freemem:()=>obs.free,totalmem:()=>obs.total},
      '../windows-system':{systemPowerShellPath:()=>shell},'./hardware':load('hardware'),
      '../../shared/requests/system-resources':{RESOURCE_DANGER_PERCENT:90},
      'node:child_process':{execFile:(file,args,options,cb)=>{
        calls.push([file,args]);
        const output=file===shell?(args[3].startsWith('Get-ChildItem')?raw.registry:raw.counters)
          :file==='nvidia-smi'?(args[0].includes('memory.used')?raw.usage:raw.inventory):raw.ioreg;
        cb(output===null?Error():null,output);
      }}
    };
    const opts={platform,stubs,arch:raw.arm?'arm64':'x64',process:{availableMemory:()=>obs.available}};
    for(const f of ['exec','gpu-mac','gpu-amd','gpu-nvidia','gpu-windows'])stubs['./'+f]=load(f,opts);
    const result=await load('sample',opts).readSummary(obs.directory);
    add(name,{raw,obs,shell},{result,calls});
  }
}
