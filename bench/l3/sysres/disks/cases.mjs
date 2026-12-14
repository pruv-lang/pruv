import {basename} from 'node:path';
export default async function cases(load, add) {
  const df = '/dev/disk2s2 100 30 70 30% ';
  for (const [key,platform,output,info='',dev=7,blocks=100] of [
    ['internal','darwin',df+'/System/Volumes/Data','Protocol: PCI-Express'],
    ['external','darwin',df+'/Volumes/USB 2',' Protocol: USB\n Volume Name: Backup Drive'],
    ['image','darwin',df+'/Volumes/Image','Protocol: Disk Image'],
    ['offline','darwin',df+'/Volumes/USB'],
    ['logical','win32','C:;System\r\nD:;\r\nE:;Test;Disk\r\n1:;bad'],
    ['mounts','linux','/dev/disk1 / ext4 rw 0 0\n/dev/disk1 /mirror ext4 rw 0 0\n/dev/sda /run/media/USB\\040Drive vfat rw 0 0\n/dev/sdb /run/x ext4\n/dev/loop0 /media/image iso9660\n/dev/sdc /var/lib/docker ext4'],
    ['remounted','linux','/dev/sda / ext4','',8],
    ['zero','win32','Z:;X','',7,10], ['empty','linux','']
  ]) {
    const labels=['Test\\x20Label'],targets=['../../disk1'],stats={blocks,bfree:30,bavail:20,bsize:4096,dev};
    const system='Volume Name: Startup';
    let calls=0;
    const {readDisks}=load('disks',{platform,stubs:{
      'node:path':{basename},'../windows-system':{systemPowerShellPath:()=> 'powershell.exe'},
      './exec':{runCommand:async(file,args)=> file!='/usr/sbin/diskutil'?output:args[1]=='/'?system:info},
      'node:fs/promises':{readFile:async()=>output,readdir:async()=>labels,readlink:async()=>targets[0],
        stat:async()=>({dev:calls++===0?7:dev}),statfs:async()=>stats}
    }});
    add(key,{platform,output,info,system,labels,targets,stats,dev:7},await readDisks());
  }
}
