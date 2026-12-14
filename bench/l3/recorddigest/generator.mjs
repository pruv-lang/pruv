// DDL and insertion order only. SQLite supplies the ordered input snapshots.
const stamp = '2026-01-02T03:04:05.000Z';
const sha = 'ad'.repeat(32);
const scene = {clipId:'clip', ms:8, kind:'manual', durationMs:30, cardId:'card', video:'/video'};
function file(id) {
  return {id, name:'파일😀'+id, path:'/copies/'+id, mode:'copy', size:123, sha256:sha,
    createdAt:stamp, durationMs:30, uploadId:'upload', origin:'ai', scene,
    sheet:{clipId:'clip',durationMs:30,video:'/video',cardId:'card',
      cells:[{number:1,ms:8,kind:'manual',name:'scene',path:'/scene'}]}};
}
function source(id) {
  return {id,projectId:'p',name:'a.txt',path:'C:\\copy/자료\\a.txt',mode:'copy',from:'a.txt',
    kind:'text',addedAt:stamp,size:0,mtimeMs:55,sourceVersion:sha,version:sha,extractor:'text',
    failedSize:44,failedMtimeMs:21,readAt:stamp,state:'done',reason:'reason',reasonI18n:{key:'why'},
    missing:['missing'],missingI18n:[null],notes:['note'],notesI18n:[null],chunkCount:4,charCount:400};
}
const turn = id => ({id,attachments:[file(id),{...file('r'),mode:'reference'}],
  steers:[{}, {attachments:file(id+'single')}, {attachments:[file(id+'s')]},{attachments:[file(id+'t'),file(id+'u')]}]});
function records(db,version,projects,variant) {
  db.exec('CREATE TABLE sessions(id TEXT PRIMARY KEY, record TEXT NOT NULL)');
  const put = (id,value) => db.prepare('INSERT INTO sessions VALUES(?,?)').run(id,
    typeof value==='string'?value:JSON.stringify(value));
  const session = {id:'z',title:'copy',pendingAttachments:[file('pending')],excludedScenes:[file('excluded')]};
  if (version<9 || variant%2) session.turns=[turn('old'),turn('older')];
  put('z',session);
  put('a',{turns:[{}, {attachments:null,steers:null}], pendingAttachments:null,excludedScenes:[]});
  put('b',{title:'copy',pendingAttachments:[{mode:1},{mode:'reference'}]});
  put('c','{"pendingAttachments":[{"mode":"co\\u0070y"}]}');
  put('d','{"pendingAttachments":[{"mode":"copy","name":"old","na\\u006de":"new","id":"\\ud83d\\ude00"}]}');
  put('e','unparsed old record');
  if (version>=9) {
    db.exec('CREATE TABLE turns(session_id TEXT NOT NULL, position INTEGER NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, PRIMARY KEY(session_id,position))');
    const insert = db.prepare('INSERT INTO turns VALUES(?,?,?,?)');
    for (const [owner,pos] of [['z',2],['a',5],['z',0],['a',1]]) {
      const id=owner+pos;
      insert.run(owner,pos,id,JSON.stringify(turn(id)));
    }
    insert.run('b',1,'empty','{"attachments":[]}');
  }
  if (projects) {
    db.exec('CREATE TABLE project_sources(project_id TEXT NOT NULL,id TEXT NOT NULL,record TEXT NOT NULL,PRIMARY KEY(project_id,id))');
    const insert = db.prepare('INSERT INTO project_sources VALUES(?,?,?)');
    const samples = [source('x'), {mode:'copy',path:'dir/'}, {mode:'copy',path:''},
      {mode:'copy',path:'x\\한😀',size:'0',sourceVersion:false},{mode:'copy',path:3}, {},
      {mode:'copy',path:'a/\ud800👀\udfff',sourceVersion:'',size:-0.125},
      {mode:'reference',path:'ignore'}, {mode:'copy',path:'z',size:1e21},
      {mode:'copy',path:'a',sourceVersion:'\udcff'}, {mode:'copy',path:null}];
    samples.forEach((v,i)=>insert.run(i%2?'a':'p',i===0?'x':String(20-i),JSON.stringify(v)));
  }
  const values=[undefined,null,true,false,{},[],[''],[null,1,[2,3],{},[]],['12'],1e21,1.23e-7,
    -4.25,0,'','😀한글','a\ud800\ufffd\udfff','\ufeff -12.5e2\u3000','0xFF','0O17','0b10','+Infinity',
    '-Infinity','inf','-0','0.000001','+3.','bad','2e400','\n\t"\\\u0001','12x',[[],[1],2],1000000000000000.25,'0x1000000000000081','0xFFFFFFFFFFFFFE80','0b11'+'0'.repeat(1100)];
  const x=values[variant%values.length];
  put('f',{pendingAttachments:[{mode:'copy',id:x,name:x,size:x,sha256:x},{mode:'copy'}]});
}
export function* cases() {
  yield [0,()=>{}];
  yield [1,db=>db.exec('CREATE TABLE empty(x); CREATE VIEW v AS SELECT * FROM empty')];
  yield [9,db=>{
    db.exec('CREATE TABLE "단""어"("key""2", "key1",v,PRIMARY KEY("key1","key""2")); CREATE INDEX i ON "단""어"(v)');
    const insert=db.prepare('INSERT INTO "단""어" VALUES(?,?,?)');
    for (const row of [[3,0,'A'],[0,2,null],[1,0,'한글\n😀'],[2,0,new Uint8Array(256).map((_,i)=>i)]]) insert.run(...row);
    db.exec('CREATE TABLE log(id INTEGER PRIMARY KEY AUTOINCREMENT, value UNIQUE); INSERT INTO log(value) VALUES (1); CREATE TABLE sqliteXhidden(x)');
  }];
  for (let i=0;i<=68;i++) yield [i,db=>records(db,i,i%3!==0,i)];
  for (let i=0;i<128;i++) yield [i,db=>{
    db.exec('CREATE TABLE "numbers" (z,"10","2","01","0","4294967295","4294967294",bytes,empty,t)');
    const insert=db.prepare('INSERT INTO numbers VALUES(?,?,?,?,?,?,?,?,?,?)');
    const sizes=[0,1,2,3,54,55,56,63,64,65,127,128,129,1024,8192,262144];
    const floats=[-0,1e21,1e-7,1.23e-7,0.000001,1e20,1.23456789012345,-1.5,Number.MIN_VALUE,Number.MAX_VALUE,Math.PI,123.456,0.1+0.2,1000000000000000.25,-1000000000000000.25];
    for (let j=3;j>=0;j--) insert.run(j,floats[(i+j)%floats.length],i,null,0,'😀','\udabc',
      new Uint8Array([0,i,j,255]),new Uint8Array(),j?'a'.repeat(i):'한😀'.repeat(sizes[i%16])+String.fromCharCode(...Array.from({length:32},(_,n)=>n))+'"\\');
  }];
}
