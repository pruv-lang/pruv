export default async function cases(load,add) {
  const ports=load('local-model-ports');
  const fallback='http://127.0.0.1:11434', other='https://[::1]:4545';
  const providers=[
    {id:'test',name:'Local',kind:'ollama',baseUrl:other,enabled:false},
    {id:'test2',name:'Alias',kind:'ollama',baseUrl:'http://localhost:11434',enabled:true},
    {id:'test3',name:'Remote',kind:'ollama',baseUrl:'https://example.invalid',enabled:true},
    {id:'test4',name:'Other',kind:'lmstudio',baseUrl:'http://localhost:1234',enabled:true}
  ];
  const lists=[{origin:fallback,models:[{name:'tiny',size:1234,sizeVram:300},{name:'tiny',size:1,sizeVram:1}]},
    {origin:other,models:[{name:'tiny',size:2000,sizeVram:2000},{name:'private',size:50,sizeVram:90}]}];
  for (const [i,[host,baseUrl,model='tiny',success=true]] of [
    ['',undefined],['localhost',other,'private'],[':3456',fallback],['0.0.0.0',undefined],['[::]:5555',undefined],
    ['https://localhost:443',other,'tiny',false],['https://remote.invalid',fallback,'private'],
    ['bad host','http://localhost:1234'],['localHOST:6666','http://127.0.0.1:6666/'],
    ['http://[::1]','http://user@127.0.0.1:11434'],['127.0.0.1:80', 'http://localhost:11434#frag'],
    ['http://localhost','https://[::1]:4545/a'],['','http://[::]:11434/'],['','http://127.0.0.1:11434?x=y'],
    ['','ftp://localhost:11434'],['','http://localhost:99999'],['','http://0.0.0.0:11434'],
    ['','http://localhost:11434','missing'],['','http://other.invalid:11434'],['','http://127.1:11434'],
    ...['127.0.1','127.1.','0177.1','127.0x0.1','0x7F000001','2130706433','0','0.0','0.0.0.0.',
        '127.0.0.2','127.1.1','127.0.0.0.1','127..1','4294967296','0128.1','127.1..','0x7f.2']
      .map(ip=>['','http://'+ip+':11434'])
  ].entries()){
    let sent=false,target=null;
    const stubs={
      '../../shared/local-model-ports':ports,
      '../local-providers':{
        listOllamaLoaded:async origin=>{target=origin;const list=lists.find(x=>x.origin===origin);if(!list)throw Error();return list.models},
        unloadOllamaModel:async (origin,name)=>{if(name!==model||origin!==target)throw Error();sent=true;if(!success)throw Error();}
      }
    };
    const m=load('local-model',{stubs, expose:['LIST_LIMIT_MS','UNLOAD_LIMIT_MS'],process:{env:{OLLAMA_HOST:host}}});
    const loaded=await m.loadedOllamaModels(providers);
    target=null;
    const result=await m.unloadLocalModel({kind:'local-model-unload',provider:'ollama',model,baseUrl},providers);
    add('server-'+i,{host,baseUrl,model,success,providers,lists},
      {limits:[m.LIST_LIMIT_MS,m.UNLOAD_LIMIT_MS],urls:m.localOllamaUrls(providers),loaded,target,sent,ok:result.ok});
  }
}
