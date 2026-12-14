import {basename} from 'node:path';
export default async function cases(load, add) {
  const df = '/dev/disk2s2 100 30 70 30% ';
  for (const [key,platform,output,info='',dev=7,blocks=100] of [
    ['internal','darwin',df+'/System/Volumes/Data','Protocol: PCI-Express'],
    ['external','darwin',df+'/Volumes/USB 2',' Protocol: USB\n Volume Name: Backup Drive'],
    ['image','darwin',df+'/Volumes/Image','Protocol: Disk Image'],
    ['mixed','darwin',df+'/System/Volumes/Data\n'+df+'/Volumes/USB 2\n'+df+'/Volumes/Image','Protocol: USB'],
    ['stat-error','linux','/dev/sda / ext4'],
    ['no-fs','win32','C:;System'],
    ['offline','darwin',df+'/Volumes/USB'],
    ['logical','win32','C:;System\r\nD:;\r\nE:;Test;Disk\r\n1:;bad'],
    ['mounts','linux','/dev/disk1 / ext4 rw 0 0\n/dev/disk1 /mirror ext4 rw 0 0\n/dev/sda /run/media/USB\\040Drive vfat rw 0 0\n/dev/sdb /run/x ext4\n/dev/loop0 /media/image iso9660\n/dev/sdc /var/lib/docker ext4'],
    ['remounted','linux','/dev/sda / ext4','',8],
    ['zero','win32','Z:;X','',7,10], ['empty','linux','']
  ]) {
    const labels=['Test\\x20Label'],targets=['../../disk1'],stats={blocks,bfree:30,bavail:20,bsize:4096,dev};
    const system='Volume Name: Startup';
    const probes=['/System/Volumes/Data','/Volumes/USB 2','/Volumes/Image','/Volumes/USB','C:\\','D:\\','E:\\','Z:\\','/','/run/media/USB Drive']
      .map(path=>({path,info:path==='/Volumes/Image'?'Protocol: Disk Image':info,dev:key==='stat-error'?null:7,stats:key==='no-fs'?null:stats}));
    const probe=path=>probes.find(p=>p.path===path);
    const prior=new Set();
    const {readDisks}=load('disks',{platform,stubs:{
      'node:path':{basename},'../windows-system':{systemPowerShellPath:()=> 'powershell.exe'},
      './exec':{runCommand:async(file,args)=> file!='/usr/sbin/diskutil'?output:args[1]=='/'?system:probe(args[1]).info},
      'node:fs/promises':{readFile:async()=>output,readdir:async()=>labels,readlink:async()=>targets[0],
        stat:async path=>{
          const p=probe(path);
          if(p.dev===null)throw Error();
          if(prior.has(path))return {dev};
          prior.add(path);
          return {dev:p.dev};
        },statfs:async path=>probe(path).stats}
    }});
    add(key,{platform,output,system,labels,targets,probes},await readDisks());
  }
}
