const ref='@[한글](chat:12345678-1234-1234-1234-123456789abc)';
const turn={id:'t',createdAt:'2026-02-01',prompt:'<invoke>Alpha</invoke> '+ref+' 한글',reply:'reply ALPHA 😀',
  attachments:[{name:'alpha.png'}],steers:[{id:'st',text:'steer Alpha'}],resultFiles:[{path:'작업/alpha.txt'}],
  appActions:[{action:'copy',code:'code01',summary:'saved',display:{detail:'detail alpha'}}],
  delivery:{chars:51,delegationIds:['d','x','missing','y','z'],childIds:['x'],text:'delivered alpha'},kept:false};
const session={id:'s',engine:'claude',updatedAt:'2026-03-02',title:'Alpha group',projectPath:'/경로',allowed:true,alive:true,
  turns:[turn,{...turn,id:'copied',prompt:'kept',kept:true,delivery:undefined},{id:'old',prompt:'old',createdAt:'2026-02-02',reply:'Alpha'}],
  delegations:[{id:'d',turnId:'t',description:'가'.repeat(39)+'😀tail',task:'preview',archived:{task:true},full:'archive alpha'},
    {id:'y',turnId:'t',task:'fallback',archived:{task:true}}],childResults:[{id:'x',childSessionId:'sub',childTitle:'🚀'.repeat(30)}]};
const old={id:'first',projectPath:'',updatedAt:'2026-03-03',title:'old',turns:[{id:'o',prompt:'alpha',createdAt:''}]};
const list=[session,old,{...old,id:'deleted',alive:false},{...session,id:'temp',temporary:true}];
export const cases=[];
for(const q of [' alpha ','한글','chat:','경로','png','steer','reply','alpha.txt','code01','detail','archive','fallback','preview','kept','old','no','', 'a'.repeat(201),'😀']){
  cases.push({q,list,skip:0,participant:false});
}
for(const q of ['alpha','경로','archive','png','한글']) cases.push({q,list,participant:true,skip:0});
for(const skip of [1,3,60]) cases.push({q:'alpha',list:Array.from({length:55},(_,i)=>({...old,id:String(i)})),skip,participant:false});
cases.push({q:'needle',list:[{...session,turns:[{...turn,prompt:'가'.repeat(65533)+'😀needle'+'z'.repeat(500)}]}],skip:0,participant:false});
for(const [q,text] of [['ㄱㅅ','경상'],['팿','패치'],['달','닭'],['닭','달기'],['x y','y/Xx'],['É','é'],['가\u3000나','나가'],['abc','a/bc'],['',''],['😀','a😀b'],['a','a'.repeat(9000)],['bc','bbb'],['한글','dir/한글.md']]) cases.push({q,text});
const envelope='<send_user_message_question_reply>\n'+JSON.stringify([{question:'가나다',answer:'violet',questionItemId:'["request_user_input_async","q",1]'}])+'\n</send_user_message_question_reply>';
for(const english of [false,true]) for(const q of ['violet','question','질문','questionItemId']){
 cases.push({english,q,participant:false,skip:0,list:[{...session,turns:[{...turn,prompt:envelope,steers:[{id:'ss',text:'hey\n\n'+envelope}]}]}]});
}
for(const q of ['dummyabc','visible','한글','dummyabcabc']){
 cases.push({q,participant:false,skip:0,hide:true,keys:['dummyabc','abcabcab'],escaped:['synthetic'],list:[{...session,title:'dummyabc visible',turns:[{...turn,prompt:'dummyabcabcab visible '+ref,reply:'synthetic visible'}]}]});
}
