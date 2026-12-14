import { posix as path } from 'node:path';

// Single snapshots. Re-read scheduling and hardware reuse have separate tests.
const hardware = {
  HARDWARE_TTL_MS: 86_400_000,
  HARDWARE_RETRY_MS: 30_000,
  hardwareCache: read => ({get: read, invalidate() {}}),
};
export default async function cases(load, add) {
  for (const [name, usage, inventory] of [
    ['uuid', ' A, 23, 512\r\nB, 101, 23\n', 'B, RTX, Lab, 4096\nA, GPU α, 8192'],
    ['bad-csv', 'A,12\n,B,1\nZ, 3.5, [N/A]\nA,N/A,0,4\nbad', 'A,X,4\nA, Y, 12x\nZ,broken'],
    ['legacy', 'A, 0, 30\nB, 0, 4', null],
    ['empty', '', ''],
    ['failure', null, null],
    ['duplicate', 'X,5,6\nX,7,8', 'X,Old,2\nX, New ,   Alpha, 20\n'],
  ]) {
    const gpu = load('gpu-nvidia', {stubs:{
      './hardware':hardware, './exec':{runCommand:async (_,args)=>args[0].includes('memory.total') ? inventory : usage}
    }});
    add('nvidia-'+name, {kind:'nvidia',usage,inventory}, await gpu.readNvidiaGpus());
  }
  for (const [name, output] of [
    ['mixed', 'GPU 00:01\n  Process ID : 17\n    Type : G\n    Name : /usr/local/bin/alpha\n    Used GPU Memory : 12 MiB\n'
      + '  Process ID: 31\r\n    Name: C:\\Tools\\render agent.exe\r\n    Used GPU Memory: [N/A]\r\n'
      + '  Process ID: 17\n    Name : later\n    Used GPU Memory : 40MiB\n'],
    ['old', '<process_info><pid>12</pid><used_memory>4 MiB</used_memory></process_info>'],
    ['partial', 'Process ID: 123\nName : /demo/\nProcess ID: 123\nUsed GPU Memory: 12 MiB\nProcess ID: 8\nName: \nUsed GPU Memory: 1,5 MiB\n'],
    ['invalid', 'Process ID: 1x\nUsed GPU Memory: 123 MiB\nProcess ID: 2\nUsed GPU Memory: 0 MiB\nProcess ID: 3'],
    ['empty', ''], ['failure', null],
  ]) {
    const gpu = load('gpu-nvidia', {stubs:{'./hardware':hardware, './exec':{runCommand:async ()=>output}}});
    add('apps-'+name,{kind:'apps',output},await gpu.readNvidiaApps());
  }
  const io = (id, fields, label) => `+-o Device <class Accelerator, id ${id}, active>\n`
    + (label ? `    "model" = "${label}"\n` : '') + `    "PerformanceStatistics" = {${fields}}\n`;
  const both = io('0x1ab', '"Device Utilization %"=188,"In use system memory"=5632','GPU A');
  for (const [name, output, arm=true] of [
    ['mixed',both + io('0xFE','"Device Utilization %" = 5') + io('0x110','"In use system memory"=0','GPU B')],
    ['repeat',both + io('0x2','"In use system memory"=3') + io('0x1ab','"Device Utilization %"=6','Updated')],
    ['malformed',io('0xZZ','"In use system memory"=53') + io('0xABC','"Unknown"=10')
      + '+-o Invalid <class IRQ, id 0x120>\n  "Device Utilization %" = 20\n'],
    ['intel',both,false], ['empty',''], ['failure',null],
  ]) {
    const gpu = load('gpu-mac',{platform:'darwin',arch:arm?'arm64':'x64',
      stubs:{'./hardware':hardware,'./exec':{runCommand:async ()=>output}}});
    add('apple-'+name,{kind:'apple',output,arm},await gpu.readAppleGpus());
  }
  const integrated = {
    card:'card7', vendor:'0X1002\n', product_name:'  Radeon Shared  ', device:'0x13',
    mem_info_vram_total:'1073741824',mem_info_vram_used:'20\n',gpu_busy_percent:'120',
    mem_info_gtt_total:'200',mem_info_gtt_used:'105',
  };
  for (const [name,cards] of [
    ['both',[integrated,{...integrated,card:'card11',product_name:null,mem_info_vram_total:'1073741825'}]],
    ['missing',[{card:'card0'}, {card:'card3',vendor:'0x1002',gpu_busy_percent:'3,6',mem_info_vram_used:'6'}]],
    ['ignored',[{...integrated,card:'card1-DP-1'}, {...integrated,card:'card0',vendor:'0x10de'}]],
    ['partial',[{...integrated,mem_info_vram_used:null},{...integrated,card:'card2',mem_info_gtt_total:'-',product_name:''}]],
    ['empty',[]]
  ]) {
    const fs = {
      readdir:async()=>cards.map(c=>c.card),
      readlink:async p=>p,
      readFile:async p=>{
        const val=cards.find(c=>c.card===p.split('/').at(-3))?.[path.basename(p)];
        if (val==null) throw Error('Missing file');
        return val;
      },
    };
    const gpu = load('gpu-amd',{stubs:{'node:path':path,'node:fs/promises':fs,'./hardware':hardware},expose:['amdHardware']});
    const gpus=await gpu.readAmdGpus('/synthetic');
    const {incomplete}=await gpu.amdHardware(cards.filter(c=>/^card\d+$/.test(c.card)).map(c=>'/synthetic/class/drm/'+c.card+'/device'));
    add('amd-'+name,{kind:'amd',cards},{gpus,incomplete});
  }
  const intro='drm-driver: amdgpu\ndrm-pdev: 0000:13:01.0\ndrm-client-id: 5\n';
  const resident=intro+'drm-resident-vram: 2 MiB\ndrm-memory-vram: 12 KiB';
  const old=intro+'drm-memory-vram: 75KiB\n';
  const {parseFdinfo}=load('gpu-amd');
  for (const [name,text] of [
    ['current',resident],['legacy',old],['fallback',old+'drm-resident-vram: 4 KB'],
    ['wrong-driver',resident+'\ndrm-driver: i915'], ['new-client','drm-driver: amdgpu\ndrm-memory-vram: 42'],
    ['zero',old+'drm-resident-vram: 0 B'], ['gib',old+'drm-resident-vram: 1 GiB'],
    ['invalid',intro+'drm-memory-vram: 3.0 MiB'], ['empty',''],
  ]) add('fd-'+name,{kind:'fd',text},parseFdinfo(text));
  for (const [name,files] of [
    ['shared',[null,resident,old,resident.replace('id: 5','id: 7')]],
    ['file-limit',[old,...Array(255).fill(null),resident.replace('id: 5','id: 8')]],
    ['byte-limit',[' '.repeat(8192)+'\n'+resident, old.padEnd(8191,' ')+'🎧']],
    ['empty',[]]
  ]) {
    const fs={
      readdir:async()=>files.map((_,i)=>String(i)),
      open:async p=>{
        const content=files[Number(path.basename(p))];
        if(content===null)throw Error('Permission denied');
        return {read:async (b,off,len)=>({bytesRead:Buffer.from(content).copy(b,off,0,len)}),close:async()=>{}};
      }
    };
    const gpu=load('gpu-amd',{stubs:{'node:path':path,'node:fs/promises':fs}});
    const map=await gpu.readAmdProcessVram([21],'/synthetic');
    add('clients-'+name,{kind:'clients',files},Object.fromEntries(map.get(21)??[]));
  }
}
