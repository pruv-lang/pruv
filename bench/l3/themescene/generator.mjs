const max = 32 * 1024 * 1024;
const hash = '0123456789abcdef.';
const index = 'Index.Html';
const asset = (path, bytes = 0) => ({path, file: hash + path.slice(path.lastIndexOf('.')+1).toLowerCase(), bytes});
const scene = (files, entry = index, layer = 'back') => ({entry, layer, files});
const full = [asset(index,4097), asset('ui/style.css',132), asset('fx/blend.FRAG',511)];
const header = (rows) => JSON.stringify(rows.map(([path,bytes]) => ({path,bytes})));
const sizes = [0,-0,0.5,-1,1,max-1,max,max+1,2**53-1,2**53,1e30,'0',true,false,null,[],{}];

export function* cases(types) {
  yield ['path','P','ui/widget/Index.HTml'];
  yield ['claims','C',[index,'ui/a.js','INDEX.HTML','한글','İ','i\u0307','ΟΣ','ος']];
  yield ['read','R',JSON.stringify(scene(full))];
  const bundle = full.map(({path,bytes})=>[path,bytes]);
  yield ['encode','E',bundle];
  yield ['decode','D',header(bundle),4740];

  const edges = ['', '.', '..', '/a.htm', '\\a.htm', 'ui\\a.html', 'A//B.htm', 'a.html/', 'a/.a.htm',
    '...htm', 'html', 'HTM', 'a.b/c', 'a/.', 'ui/../a.htm', 'a/./a.htm', 'a.htm\n', 'a.html\r',
    '🙂.HTM','한글.Html','x.İ','x.ΟΣ','x.ΟΣ.Σ','K','𐐀','ẞ','A\u0301Σ','Σ\u0301A','x.ℍtml',
    'a.htｍ','\0a.htm','index','js','-._-.htm','___..html','a'.repeat(115)+'.html',
    'a'.repeat(116)+'.html','한🙂'.repeat(10000)+'.HTML','a.'+'Σ'.repeat(10000)];
  for (const path of edges) yield ['-','P',path];
  // Stress scalar mappings, multi-scalar expansions and final sigma context.
  for (const c of ['A','É','Σ','\u0301','中','🙂','.',"'",'\u200c','\u0345']) {
    for (const d of ['A','Σ','\u0301','中','🙂','.',"'",'\u200c','\u0345']) yield ['-','P','x.'+c+'Σ'+d];
  }
  for (let mask=0; mask<16; mask++) {
    const html=[...'html'].map((c,i)=>mask&(1<<i)?c.toUpperCase():c).join('');
    yield ['-','P','a.'+html];
    yield ['-','P','한글.'+html.slice(0,3)];
  }
  for (const ext of [...types,'exe','constructor','__proto__','toString','hTML','htM','html?x','']) {
    for (const dir of ['', 'a/', 'a/b/c/', 'a/b/c/d/', '/','../','a//','한/','a.//','a./']) {
      for (const stem of ['a','Z_9','-','.a','a.b','a..','']) {
        yield ['-','P',dir+stem+'.'+ext];
        yield ['-','P',dir+stem+'.'+ext.toUpperCase()];
      }
    }
  }
  for (let i=0;i<256;i++) {
    const c=String.fromCodePoint(i);
    for (const path of [c+'.html','a'+c+'.html','x.'+c+'tml','x.htm'+c]) yield ['-','P',path];
  }
  for(const paths of [[],edges,edges.flatMap(s=>[s,s.toUpperCase(),s.toLowerCase(),s]),
    ['Å','A\u030A','Å','İ','I','ı','i','ß','SS','ẞ','ΟΣ','οσ','ος','𐐀','𐐨','한😀','한😀'],
    Array.from({length:1024},(_,i)=>'a/'+i%257+'.htm')]) yield ['-','C',paths];

  const json = value => ['-','R',JSON.stringify(value)];
  const base=scene([asset(index)]);
  for(const value of [null,{},[],false,1,'', {layers:[{type:'shapes',items:[]}]},
    {op:'scene',assetId:'a',themeId:'b',layer:'back',remove:false},scene([]),
    scene(full,index,'front'), scene(full.slice().reverse()),scene(full,'INDEX.HTML'),
    scene(full,'ui/style.css'),scene([...full,asset('index.html')]),scene([...full,full[0]]),
    {...base, unknown:{files:[{}]}, files:[{...asset(index),extra:['한글',{},null]}]},
    scene([asset(index),...types.map(ext=>asset('x.'+ext))])]) yield json(value);
  for (const bad of [undefined,null,false,true,1,'','BACK','🙂','a'.repeat(4096),{},[],[null],[{}]]) {
    for (const key of ['layer','files','entry']) yield json({...base,[key]:bad});
    for (const key of ['path','file','bytes']) yield json(scene([{...asset(index),[key]:bad}]));
    if (bad!==undefined) yield json(scene([asset(index),bad]));
  }
  for (const path of edges) yield json(scene([asset(index),asset(path)]));
  for (const file of [hash+'HTML',hash+'htm',hash+'html\n',hash.toUpperCase()+'html',
    'f'.repeat(15)+'.html','g'.repeat(16)+'.html','0'.repeat(17)+'.html',hash+'html','0'.repeat(16)+'.html'])
    yield json(scene([{...asset(index),file}]));
  for(const n of sizes) yield json(scene([asset(index,n)]));
  for(const n of [0,1,2]) yield json(scene([asset(index,max-1),asset('x.js',n)]));
  for(const n of [1,2,31,32,33,64]) {
    const rows=[asset(index),...Array.from({length:n-1},(_,i)=>asset('x/'+i+'.js',i))];
    yield json(scene(rows));
    yield ['-','E',rows.map(f=>[f.path,f.bytes])];
    yield ['-','D',JSON.stringify(rows),n*(n-1)/2];
  }
  yield json({layers:[{type:'particles',shape:'text',path:'x',text:'별',colors:['#fff'],
    count:1,size:[1,2],speed:[1,2],angle:0,sway:0,spin:0,opacity:[0,1]}]});
  for (const ext of types) {
    const path='a/b/c/Scene.'+ext.toUpperCase();
    yield json(scene([asset(index),asset(path)]));
    yield json(scene([asset(index),{...asset(path),file:hash+'xyz'}]));
    yield ['-','D',header([[index,0],[path,257]]),257];
  }
  const raw=JSON.stringify(base);
  for(let i=0;i<raw.length;i++) {
    yield ['-','R',raw.slice(0,i)+raw.slice(i+1)];
    yield ['-','R',raw.slice(0,i)+'\\'+raw.slice(i)];
  }
  for (const number of ['0','-0','1.0','1e1','3.3554432e7','1e-999','1e999','1.0000000000000001','01','.2','1.','+1','1e','NaN']) {
    yield ['-','R',raw.replace('"bytes":0','"bytes":'+number)];
    yield ['-','D','[{"path":"a.htm","bytes":'+number+'}]',1];
  }
  for(const s of ['',raw+'{}',raw+',','\uFEFF'+raw,' \n'+raw+'\t',raw.slice(0,-1)+',}',
    raw.replace('Index','\\u0049ndex'),raw.replace('Index','\\ud800'),raw.replace('path','p\\u0061th'),
    raw.replace('{"entry"', '{"entry":false,"entry"'),raw.slice(0,-1)+',"layer":null}',
    raw.replace('"bytes":0','"bytes":null,"bytes":0'),raw.slice(0,-1)+',"x":"\\udfff\\ud800\\udc00"}',
    raw.slice(0,-1)+',"x":'+'['.repeat(4096)+'0'+']'.repeat(4096)+'}']) yield ['-','R',s];

  for(const rows of [[],[[index,0]],[[index,256],['a.png',513]], [['',1]],
    [['a.js',2],[index,1]], [[index,1],['INDEX.HTML',3]], edges.map(s=>[s,4]),
    [[Array.from({length:32},(_,i)=>String.fromCharCode(i)).join('')+'"\\/\u2028\u2029한🙂',100]],
    [[index,max]],[[index,max-1],['a.js',1]],[[index,max],['a.js',1]],[[index,max+1]]]) {
    if (rows[0]?.[1]!==max || rows.length===1) yield ['-','E',rows];
    yield ['-','D',header(rows),rows.reduce((n,r)=>n+r[1],0)];
  }
  const good=header([[index,0]]);
  for(const h of ['','[]','{}','null','[null]','[{}]',good+'!', '\uFEFF'+good, '\uFEFF\uFEFF'+good,
    good.padEnd(16383),good.padEnd(16384),good.padEnd(16385),good.replace('Index','\\u0049ndex'),
    good.replace('"bytes":0','"bytes":1,"bytes":0'),good.replace('"bytes":0','"bytes":0,"bytes":null'),
    ...edges.map(path=>header([[path,0]])), ...sizes.map(bytes=>header([[index,bytes]]))]) yield ['-','D',h,0];
  for(const bytes of [[],[0],[0,0],[0,0,0],[255,255,255,255],[0,0,0,1],[0,0,1,0,91,93]]) yield ['-','B',Buffer.from(bytes),0];
  for(const seq of [[0xff],[0xc0,0xaf],[0xed,0xa0,0x80],[0xe2,0x82],[0xf4,0x90,0x80,0x80]]) {
    yield ['-','D',Buffer.concat([Buffer.from(good.slice(0,-2)+',"x":"'),Buffer.from(seq),Buffer.from('"}]')]),0];
  }
  for(const n of [0,1,2,3,4,255,256,511,512,65536]) {
    for(const size of [n,n+1,Math.max(0,n-1)]) yield ['-','D',header([[index,n]]),size];
  }
}
