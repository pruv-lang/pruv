export default async function cases(load,add){
  for(const [name,output,success] of [['ok','hello',true],['empty','',true],['failed','partial',false],['throw','',false]]) {
    const execFile=(f,a,o,done)=>{if(name==='throw')throw Error();done(success?null:Error(),output);};
    const api=load('exec',{stubs:{'node:child_process':{execFile}}});
    add(name,{kind:'stdout',success,output},await api.runCommand('fixture',[]));
  }
  for(const platform of ['darwin','linux','win32']){
    const mount='/Volumes/Test Drive', shell='C:\\fixture\\powershell.exe', pid=4299, calls=[];
    const execFile=(file,args,{timeout,env,maxBuffer,killSignal,windowsHide},done)=>{
      calls.push({file,args,timeout,locale:env.LC_ALL,cap:maxBuffer,kill:killSignal,hidden:windowsHide});
      done(null,file==='/bin/df'?'/dev/disk2 3 1 2 33% '+mount:'');
    };
    const stubs={'node:child_process':{execFile},'./hardware':load('hardware'),
      '../windows-system':{systemPowerShellPath:()=>shell}};
    stubs['./exec']=load('exec',{platform,stubs});
    const read=(name,...expose)=>load(name,{platform,arch:'arm64',stubs,expose});
    const check=kind=>add(platform+'-'+kind,{platform,kind,pid,shell,mount},calls.shift());
    await read('processes').readProcessTable();check('table');
    if(platform!=='win32'){
      stubs['./processes']=read('processes'); const c=read('cleanup','startOf','startsOf');
      await c.startOf(pid);check('start');
      await c.startsOf([pid]);check('starts');
    }
    if(platform==='darwin'){
      stubs['node:os']={totalmem:()=>2**34};
      stubs['node:util']={promisify:()=>async(file,args,{timeout})=>{
        calls.push({file,args,timeout});return {stdout:'1'};
      }};
      await read('memory-gate','sample').sample();check('pressure');
      await read('gpu-mac').readAppleGpus();check('apple');
    }else{
      const n=read('gpu-nvidia');
      await n.readNvidiaGpus();check('usage');check('devices');
      await n.readNvidiaApps();check('apps');
    }
    if(platform==='win32'){
      await read('gpu-windows').readWindowsGpus(false);check('counters');check('inventory');
    }
    if(platform!=='linux'){
      await read('disks','discoverEntries').discoverEntries();check('disks');
      if(platform==='darwin')check('volume');
    }
    if(calls.length) throw Error('unexpected command');
  }
}
