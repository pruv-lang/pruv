// Only synthetic service answers. The archive supplies the decisions.
const id = n => 'aB123456-7890-aBcD-0123-'+n.toString(16).padStart(12,'0');
const [a,b,c,t,m] = [1,2,3,4,404].map(id);
const at = n => '2026-12-'+String(n).padStart(2,'0')+'T00:00:00.000Z';

function fixture(seed, text, old=false) {
    const sessions = Array.from({length: 5+seed%30}, (_,i) => ({
        id:id(i+1), updatedAt:at(i<3 ? 15 : 1+(seed+i*13)%28),
        projectPath:i%2?'/온/🌕':'/p', title:text+i, preview:i?text:'',
        comments:17+i, openComments:200+i, foreign:i===1,
        draft:{text, revision:i+1, ...(i===3?{temporary:true}:{})},
        ...(!old && (i===3 || (i>4 && (i+seed)%8===2))?{temporary:true}:{}),
        ...(!old && i!==2?{pinned:i<2 || (i+seed)%5===3}:{})
    }));
    const folders = [5,3,4,2,1].map((k,i)=>({
        id:id(k),name:text+i,createdAt:at(i===0?2:1),
        ...(!old && i<3 ? {order:i%2}:{}),
        ...(!old && i!==3 ? {path:i===1?'':'/folder/'+k,auto:true}:{})
    }));
    const projects = [{id:a,name:text,path:'/p',createdAt:at(1),...(!old?{
        folders:[{path:'/p/extra'},{path:'/온/🌕'}],defaultFolderId:c,groupId:b,
        rolePolicy:{preset:'custom',roles:{},rules:{}},rolePolicyState:'unknown',
        rolePolicyRevision:'rev-4',autoCompactTokens:0
    }:{})}];
    const tags=[{id:a,color:'sand'}, {id:b,color:'#ac12ef',name:text}];
    const projectPaths=['/p','/온/🌕','/p'];
    const workspace=['/workspace',null,undefined,''][seed%4];
    const statuses={'/p':{branch:'작업',commit:'1234abcd',worktree:true},'/온/🌕':{missing:true}};
    const views=[];
    function add(same,last,runs,extra={}) {
        views.push({id:id(200+views.length),name:text,engine:'codex',projectPath:'/p',
            ...(same!==undefined?{chat:{kind:'same',sessionId:same}}:{}),
            lastSessionId:last,runs:runs.map((sessionId,i)=>({
                id:id(700+i),due:at(1),at:at(2),trigger:'time',phase:'started',sessionId
            })),...extra});
    }
    add(a,b,[c],{nextAt:at(3),paused:true});
    add(t,a,[b]); add(m,t,[m,t,c,a],{nextAt:''});
    add(undefined,undefined,[undefined,'',m,b]);
    add('',m,[m,t]); add(a,b,[c],{done:true}); add(a,b,[c],{chat:{kind:'none'}});
    add(a,b,[c],{local:{set:true,timeoutSeconds:10}}); add(a,b,[c],{script:{set:true,on:'time',waiting:true,actionRev:4}});
    add(undefined,c,[],{chat:{kind:'new'}});
    for(let i=0;i<seed%7;i++) add(id(5+i),b,[t,m,c],{paused:true});
    return {sessions,views,folders,projects,tags,workspace,projectPaths,statuses,
        visible:'visible '+text,hidden:'hidden '+text};
}

export function* cases(){
    const full=fixture(0,'한글 🐋\n\t"\\\0');
    yield ['rows',undefined,full];
    yield ['rows',[c,a,t,m,c],full];
    yield ['open',a,full];
    yield ['open',m,{...full,ended:[m]}];
    yield ['rows',[m,t,m],{...full,ended:[m]}];
    yield ['open',c,{...full,statuses:{}}];
    yield ['rows',null,{...full,projects:[{...full.projects[0],folders:[]}]}];
    const empty={sessions:[],views:[],folders:[],projects:[],tags:[],projectPaths:[],
        statuses:{},visible:'',hidden:'hidden'};
    for(const d of [empty,full,fixture(1,'',true),fixture(2,'가🎨'.repeat(4096))]){
        for(const arg of [undefined,null,[],[a],[m],[t],[t,a,b,t,m,m,a]]) yield ['rows',arg,d];
        for(const arg of [a,b,c,t,m,'',null,undefined,{},[a],false]) yield ['open',arg,d];
    }
    for(const arg of [a,'',0,1,true,false,{},[a,0],[null],[undefined],[[]],[{}],[a,false]])
        yield ['rows',arg,full];
    for(const n of [999,1000,1001]){
        yield ['rows',Array.from({length:n},(_,i)=>[a,b,m,t,c][i%5]),full];
        yield ['rows',[...Array(n-1).fill(a),'bad'],full];
    }
    for(const s of ['',a+'\n',a+' ',a.toLowerCase(),a.toUpperCase(),'f'.repeat(65536)])
        yield ['rows',[s],full];
    for(let i=0;i<a.length;i++) for(const x of ['','-','g','F','0','９','\0','aA'])
        yield ['rows',[a.slice(0,i)+x+a.slice(i+1)],full];
    for(let i=0;i<80;i++){
        const d=fixture(i,['','😀','e\u0301','서울','abc'][i%5]);
        if(i%7===0)d.views=[];
        if(i%8===0)d.statuses={};
        if(i%9===0)d.sessions.reverse();
        if(i%10===0)d.sessions[0].hidden=true; // Independent isTemporary answer.
        if(i%11===0)d.sessions[3].hidden=false;
        if(i%12===0)d.sessions[0].id='old';
        yield ['rows',i%2?null:undefined,d];
        yield ['rows',Array.from({length:i},(_,k)=>id(1+(k*7+i)%39)),d];
        yield ['open',i%12===0?'old':id(i%10+1),d];
    }
}
