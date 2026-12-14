// Synthetic command / read-only events. No subprocesses or real files.
export function cases() {
  const start = (name,note,id='u') => ['toolStart',{id,name,type:'tool_use',input:{}},note];
  const use = (name,input,note,id='u') => ['toolUse',{id,name,type:'tool_use',input},note];
  const result = (content,detail,failed=false,declined=false,id='u') =>
    ['toolResult',{type:'tool_result',tool_use_id:id,content,is_error:failed},detail,declined];
  const tick = ms => ['tick',ms];
  const close = ['close'];
  const parts = [null,{},'ignored',{type:'text',text:'앞부분'},{type:'image',source:{}},{type:'other',text:''},
    {type:''},{type:'tool_reference',text:'뒤쪽 😀'}];
  const rows = [
    [],[close],[result('before')],[start('Bash'),close,result('too late')],
    [start('Bash','old'),start('Read','new'),use('Read',{file_path:'x.jpg'}),result('done')],
    [start('Bash','note'),use('PowerShell',{command:'codex exec hello'},'next'),tick(200),result(parts)],
    [start('PowerShell','prior'),use('PowerShell',{command:'echo 1'},''),result('output')],
    [start('Bash',undefined,''),use('Bash',{},undefined,''),result('no',null,false,false,'')],
    [use('Bash',{},undefined,'🙌'.repeat(101))],[use('Read',{},undefined,'🙌'.repeat(100))],
    [use('Bash',{command:'claude -p hi'}),use('Grep',{}),result('one'),result('duplicate'),use('Bash',{})],
    [use('Bash',{command:'env -S "grok -p hi"'}),tick(200),result('body',{stdout:'out',stderr:'err'})],
    [use('Bash',{command:'echo done'}),result('ignored',{stdout:'',stderr:''})],
    [use('Bash',null),result(parts,{stdout:42,stderr:false})],
    [use('Bash',{}),result('ignored',{stderr:'only error'})],
    [use('Bash',{}),result('ignored',{stdout:'only stdout'})],
    [use('Bash',{}),result([{text:'가'.repeat(100001)},{type:'last'}])],
    [use('Bash',{command:'sh -c "codex e test"'}),result('ok',{},true,true)],
    [use('Read',{file_path:'',notebook_path:'skipped.jpg',path:'a.bmp'}),result('not shown')],
    [use('Read',{notebook_path:'first.png',path:'second.webp'})],
    [use('Grep',{pattern:'hello',path:'docs',output_mode:'content',glob:'*.md',head_limit:100})],
    [use('Glob',{pattern:'*.ts'})],[use('LS',{path:'./project'})],
    [start('Bash','a','a'),start('Read','b','b'),tick(25),use('Bash',{command:'pwd'},undefined,'a'),
      result('r',null,false,false,'b'),tick(25),result('r',null,false,false,'a')],
    [...Array.from({length:202},(_,i)=>use('Bash',{},undefined,'id'+i)),
      result('ok',null,false,false,'id0'),use('Read',{},undefined,'id201'),start('Read',undefined,'id201')],
  ];
  for (const name of ['Bash','PowerShell','Read','Grep','Glob','LS']) {
    const input = {command:'## **한국어**\r\n두 번째 줄',description:'demo',timeout:90,run_in_background:false,
      dangerouslyDisableSandbox:false,file_path:'/tmp/테스트.JpEg',notebook_path:'book.ipynb',
      offset:0,limit:12,pages:'1-2',pattern:'한글',path:'/docs',glob:'*.md',type:'md',context:1};
    rows.push([start(name,'n'),tick(1),use(name,input),tick(17),result(parts)],
      [start(name),tick(2),result('declined',null,true,true),use(name,input)],
      [use(name,input,'note'),tick(12),result('failure',null,true)],
      [use(name,{}),result(parts,{},false,true)], [use(name,{command:''}),close]);
  }
  for (const path of ['','a.png','a.jpg','A.JPEG','.GIF','.WebP','a.bmp','file.svg',
      'x.png\n','x\0.jpg','a'.repeat(4092)+'.png','a'.repeat(4093)+'.png']) {
    rows.push([use('Read',{path}),result('unused')]);
  }
  for (const n of [0,1,299,300,301,1999,2000,2001,10000]) {
    const text = '한'.repeat(n);
    rows.push([use('PowerShell',{command:text}),result(text)],
      [use('Bash',{command:'\uFEFF'+text+'\u3000'}),result(parts,{stdout:text,stderr:'err'})]);
  }
  return rows;
}
export function encode(events) {
  const a=[events.filter(e=>e[0]!=='tick').length];
  const hex=x=>Buffer.from(typeof x==='string'?x:'').toString('hex');
  const opt=x=>typeof x==='string'?hex(x):'-';
  let now=1700000000000;
  for(const [method,block,p,declined] of events) {
    if(method==='tick'){now+=block; continue;}
    const isResult=method==='toolResult', b=block??{}, input=b.input??{};
    const parts=Array.isArray(b.content) ? b.content.filter(x=>x && typeof x==='object'&&!Array.isArray(x)):[];
    a.push(method,hex(isResult?b.tool_use_id:b.id),now,hex(isResult?'':p),hex(b.name),
      opt(input.command),opt(input.file_path),opt(input.notebook_path),hex(input.pattern),hex(input.path),
      opt(b.content),parts.length);
    for(const part of parts) a.push(opt(part.text),opt(part.type));
    a.push(opt(p?.stdout),opt(p?.stderr),Number(b.is_error===true),Number(!!declined));
  }
  return a.join(' ');
}
