// Load the archived source only, letting Node strip types and resolve TS imports.
const fs = require('node:fs');
const path = require('node:path');
const {stripTypeScriptTypes} = require('node:module');
const {createInterface} = require('node:readline');
const [dir, piece] = process.argv.slice(2);
const load = name => require(path.join(dir, name + '.ts'));
require.extensions['.ts'] = (m, file) => {
  const src = stripTypeScriptTypes(fs.readFileSync(file, 'utf8'));
  m._compile(src, file);
};
require("node:module").registerHooks({resolve(name, ctx, next) {
  return next(name.startsWith(".") && !path.extname(name) ? name + ".ts" : name, ctx);
}});
let trace;
if (piece==='archive') {
  const fsp=require('node:fs/promises');
  for(const name of ['rm','mkdir','writeFile','rename','readFile']) {
    const actual=fsp[name];
    fsp[name]=function(...args) {
      if (trace) {
        const paths=args.slice(0,name==='rename'?2:1).map(p=>path.relative(trace.base,p).split(path.sep).join('/'));
        trace.ops.push([name,...paths]);
      }
      return actual.apply(this,args);
    };
  }
  require('node:module').syncBuiltinESMExports();
}
const api = load(piece);
async function oracle(c) {
  switch (piece) {
    case 'zip': {
      const n = api.zipUncompressedTotal(Buffer.from(c.hex, 'hex'));
      return n === Infinity ? 'Infinity' : n;
    }
    case 'decode': {
      const b = Buffer.from(c.hex, 'hex');
      return [api.decodeBytes(b),api.looksBinary(b)];
    }
    case 'chunker': {
      const s=c.lines.join('\n'), n=c.limit, ocr=c.ocr?{confidence:57.5,blurry:true}:undefined;
      return [api.splitText(s,n),api.chunkPage(7,s,n,ocr),api.chunkImage(s,n,ocr),
              api.chunkLines(c.lines,n),api.chunkBlocks(c.lines.map((text,i)=>({n:3*i+2,text})),n)];
    }
    case 'search': {
      const bytes=api.buildIndex(c.texts).toString('utf8');
      return [api.needsCodePointIndex(c.legacy),api.tokenize(c.query),bytes,
        [...api.scoreIndex(JSON.parse(bytes),c.query)]];
    }
    case 'png': {
      const out=api.encodePng({width:c.w,height:c.h,kind:c.k,data:Buffer.from(c.hex,'hex')},c.cap);
      return out?.toString('hex') ?? '';
    }
    case 'archive': return archiveCase(c);
    default: throw Error(piece);
  }
}
(async () => {
  for await (const line of createInterface({input:process.stdin}))
    console.log(JSON.stringify(await oracle(JSON.parse(line))));
})();

async function archiveCase(c) {
  const base=fs.mkdtempSync(path.join(dir,'synthetic-'));
  const file=(...p)=>path.join(base,...p);
  const read=(...p)=>fs.readFileSync(file(...p),'utf8');
  const write=(...p)=>{const text=p.pop();fs.writeFileSync(file(...p),text)};
  const save=Date.now;
  try {
    if (c.op==='roots') {
      const under=c.paths.map(p=>api.isUnder(p,c.root));
      api.markRootEnded(c.root); api.markRootEnded(c.root);
      const ended=c.paths.map(api.isRootEnded);
      api.reopenRoot(c.root);
      return [under,ended,c.paths.map(api.isRootEnded)];
    }
    if (c.op==='cache') {
      const result=[];
      for(let i=0;i<c.n;i++) fs.mkdirSync(file(String(i)));
      for (const [i,stamp] of c.reads) {
        const d=file(String(i));
        for (const name of ['index.json','chunks.json']) {
          const p=path.join(d,name);
          if (!fs.existsSync(p)) fs.writeFileSync(p,'[]');
          fs.utimesSync(p,1700000000+stamp,1700000000+stamp);
        }
        trace={base,ops:[]};
        await api.readIndex(d);
        await api.readChunkHeads(d);
        result.push([api.archiveCacheSizes(),trace.ops]);
        trace=undefined;
      }
      api.markRootEnded(base);
      const rejected=await api.readIndex(file('0')).then(()=>false,()=>true);
      api.reopenRoot(base);
      const drops=[];
      for(let i=0;i<c.n;i++)drops.push(api.dropArchiveCaches(file(String(i))));
      return [result,rejected,drops,api.archiveCacheSizes()];
    }
    if (c.op==='evict') {
      Date.now=()=>c.now;
      for (const e of c.entries) {
        if(!e.is_dir){write(e.name,'file');continue}
        fs.mkdirSync(file(e.name));
        write(e.name,'meta.json',JSON.stringify({v:e.v,status:e.status?{}:null,bytes:e.bytes}));
        fs.utimesSync(file(e.name),e.mtime/1000,e.mtime/1000);
      }
      const removed=await api.evict(base,c.limit,new Set(c.pinned),c.keep);
      const erased=c.entries.filter(e=>!fs.existsSync(file(e.name))).map(e=>e.name);
      return [removed,erased,c.entries.map(e=>load('versions').VERSION_PATTERN.test(e.name))];
    }
    Date.now=()=>c.now;
    const {version,index}=c.data;
    if (c.replacing)fs.mkdirSync(file(version));
    trace={base,ops:[]};
    const bytes=await api.writeArchive(base,'.tmp-test',{...c.data,index:Buffer.from(index)});
    const ops=trace.ops;
    trace=undefined;
    const d=file(version);
    const original=read(version,'meta.json');
    const meta=JSON.parse(original);
    if(c.mode==='legacy')delete meta.codePointIndex;
    if(c.mode==='invalid')meta.v=2;
    if(c.mode==='missing')delete meta.status;
    write(version,'meta.json',JSON.stringify(meta));
    const accepted=!!await api.readMeta(d);
    const heads=await api.readChunkHeads(d);
    const rows=await api.readChunks(d,c.first,c.last);
    const repaired=await api.readIndex(d);
    const blocks=c.data.blocks?read(version,'blocks.json'):null;
    if (blocks!==null && JSON.stringify(await api.readBlocks(d))!==blocks) throw Error("block read mismatch");
    if (c.data.previewHtml!==undefined && await api.readPreviewHtml(d)!==c.data.previewHtml)
      throw Error("preview mismatch");
    if (read(version,'index.json')!==index) throw Error("index mutated");
    return [bytes,fs.readFileSync(file(version,'chunks.bin')).toString('hex'),read(version,'chunks.json'),
            blocks,heads,rows,JSON.stringify(repaired),accepted,ops,original];
  } finally {
    Date.now=save;
    api.dropArchiveCaches(base);
    fs.rmSync(base,{recursive:true,force:true});
  }
}
