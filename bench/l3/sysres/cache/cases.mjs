export default async function cases(load,add){
  for(const [name,kind,events] of [
    ['seconds','exec',[[0,1],[999,2],[1000,null],[1001,3],[1002,4],[2001,5]]],
    ['ttl','hardware',[[0,1],[86399999,2],[86400000,3],[86400001,4,4],[86400002,5,8],[86430001,8,8],[86430002,8,8]]],
    ['race','hardware',[[0,1],[1,2,null,true,true],[2,null],[30001,3],[30002,4],[30003,5,null,true]]],
    ['failure','hardware',[[0,null],[29999,1],[30000,2],[30001,null,7],[30002,8,8]]],
    ['volumes','disks',[[0,1],[59999,2],[60000,3],[60001,4],[120000,null],[120001,5],[180000,6],[180001,7]]],
    ['warm','disks',[[0,1,null,false,false,true],[1,2],[60000,3,null,false,false,true],[60001,4],[60002,5]]],
    ['cold-error','disks',[[0,null],[100,1],[60000,2],[60001,3]]]
  ]){
    let reads=0,next;
    const produce=async()=>{reads++;return next};
    const opts={platform:'win32',stubs:{'../windows-system':{systemPowerShellPath:()=>''},
      './exec':{runCommand:async()=>{let n=await produce();return n===null?null:'C:;'+n}},
      'node:fs/promises':{stat:async()=>({dev:1})}},expose:kind==='disks'?['disksList']:[]};
    const m=load(kind,opts);
    const hw=m.hardwareCache?.(produce);
    const get=m.cacheForOneSecond?.(async()=>{let n=await produce();if(n===null)throw Error();return n;});
    const expected=[],steps=[];
    for(const [ms,n,match=null,reset=false,race=false,warm=false] of events){
      opts.now=1790000000000+ms;
      next=n;
      const before=reads;
      if(reset)hw.invalidate();
      const request=()=>hw?hw.get(v=>match===null||match===v):get?get():warm?m.warmDisks():m.disksList();
      const first=request(),second=request();
      if(race)hw.invalidate();
      const [value]=await Promise.all([first,second]).catch(()=>[null]);
      await new Promise(resolve=>setImmediate(resolve));
      if(reads-before>1)throw Error('uncoalesced');
      steps.push({at:opts.now,next,match,reset,race,warm});
      expected.push({started:reads>before,value:warm?null:kind==='disks'?(value.length?Number(value[0].name.split(' ')[0]):0):value??null});
    }
    add(name,{kind,steps},expected);
  }
}
