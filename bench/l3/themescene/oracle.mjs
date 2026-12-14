import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';

const read = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
const url = source => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64');
const catalog = url(read('shared/theme-catalog').replace('./conversation-color',url(read('shared/conversation-color'))));
const {THEME_SCENE_TYPES} = await import(catalog);
const api = await import(url(read('logic/theme-scene').replace('../shared/theme-catalog',catalog)));
const hex = s => 's'+Buffer.from(s).toString('hex');
const payload = (n,seed=0) => {
  const bytes=Buffer.alloc(n);
  for(let i=0;i<n;i++) bytes[i]=i*37+seed;
  return bytes;
};
const input=openSync('work/inputs','w'), output=openSync('work/oracle','w');
const counts={};
for(const [smoke,op,v,n] of cases(Object.keys(THEME_SCENE_TYPES))) {
  let fields, result;
  if(op==='P') {
    fields=[hex(v)];
    result=Buffer.concat([Buffer.from([+api.isSceneEntry(v), +api.isScenePath(v)]),Buffer.from(api.sceneExtension(v))]);
  } else if(op==='C') {
    fields=v.map(hex);
    result=Buffer.from(v.map(api.scenePathClaims()));
  } else if(op==='R') {
    fields=[hex(v)];
    let raw=null;
    try {raw=JSON.parse(v);} catch {}
    const scene=api.readThemeScene(raw);
    result=Buffer.from(scene ? [scene.entry,scene.layer,...scene.files.flatMap(f=>[f.path,f.file,f.bytes])].join(' ') : '-');
  } else if(op==='E') {
    fields=v.flatMap(([path,size])=>[hex(path),size]);
    result=api.encodeSceneBundle(v.map(([path,size],i)=>({path,bytes:payload(size,i)})));
  } else {
    const head=Buffer.from(v);
    const prefix=Buffer.alloc(4);
    prefix.writeUInt32BE(head.length);
    const start=op==='B'?head:Buffer.concat([prefix,head]);
    fields=[hex(start),n];
    const files=api.decodeSceneBundle(Buffer.concat([start,payload(n)]));
    result=files ? Buffer.concat(files.flatMap(f=>[Buffer.from(f.path+' '+f.bytes.length+' '),f.bytes])) : Buffer.from('-');
  }
  const key=op==='B'?'D':op;
  counts[key]=(counts[key]??0)+1;
  writeFileSync(input,[smoke,key,...fields].join(' ')+'\n');
  const len=Buffer.alloc(4);
  len.writeUInt32BE(result.length);
  writeFileSync(output,len);
  writeFileSync(output,result);
}
closeSync(input);
closeSync(output);
console.log(counts);
