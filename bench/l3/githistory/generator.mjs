const a='a'.repeat(40), b='b'.repeat(64), c='c'.repeat(40), d='d'.repeat(40);
const fs='\x1f', rs='\x1e', z='\0';
const log=(id=a,refs='')=>[id,b+' '+c,'작가😀',172800,'fix\t한글',refs].join(fs)+rs+'\n';
const header=(id=a)=>rs+[id,'Author',42,'subject'].join(fs)+'\n';
const cases=[];
const add=(kind,fields)=>cases.push({kind,oid:a,cut:false,...fields});
for(const data of ['',log(),log(b,'HEAD -> refs/heads/한글, refs/remotes/o/dev, refs/remotes/o/HEAD, tag: refs/tags/v1, HEAD'),log()+log(b)+log(c),'bad'+rs+log(),a+rs,log().repeat(100),log().repeat(101),log()+a,a+"\n"+rs,log(a,'refs/heads/'+ 'a'.repeat(6000)),[...Buffer.from(a+fs+fs),255,30]]){
 add('list',{data});
}
add('list',{data:log()+a,cut:true});
const meta=['author',123,'커밋한 사람',456,'subject',' body\nsecond'+fs+'end '].join(fs);
const splitBody=['author',123,'committer',456,'subject','x'.repeat(19999)+'😀'].join(fs);
const changed=['A','가','M','x','D','d','R090','old','new','C100','orig','copy','T','t',''].join(z);
for(const fields of [{},{line:a},{line:b},{oid:'bad'},{wanted:c},{wanted:d},{wanted:'bad'},{meta:''},{meta:splitBody},{meta:meta+'가'.repeat(20001)},{changed:'A\0x\0'.repeat(2001)},{changed:'M\0xx\0R100\0old'},{cut:true},{metaCut:true},{cut:true,metaCut:true}]){
 add('detail',{line:[a,b,c].join(' ')+'\n',wanted:'',meta,changed,metaCut:false,...fields});
}
for(const data of ['',header(),header()+'M\ta\n',header()+'D\told\n',header()+'C100\tx\ty\n',header()+'\nR095\told\tnew\n'+header(b),header()+'A\t"\\355\\225\\234"\n',header()+'A\t"\\377"\n',header()+'M\t"a\\tb\\n"\n',header('bad')+header(c),header().repeat(200)]){
 add('follow',{data,prefix:'sub/',path:'한글.txt'});
}
add('follow',{data:header()+header(c),prefix:'',path:'a',cut:true});
const blob='ab blob 4\n';
for(const fields of [{},{line:a},{line:a,right:'missing'},{leftInfo:{timeout:true}},{rightInfo:{cut:true}},
 {rightBlob:{timeout:true}},{leftBlob:{cut:true}},{rightBlob:{code:1,err:'  한글'}},{left:'bad',rightBlob:{timeout:true}},
 {left:''},{left:'x:missing'},{left:'_missing'},{right:'x missing'},{left:'bad'},{left:'ab commit 4'},{right:'ab tree 7'},{left:'abc blob 2097153'},{before:[0,1]},{after:[255]},{before:'\ufeff\ufeff한글'},{before:'x'.repeat(8000)+'\0'},{left:'wrong',right:'abc tree 3',old:'file'}]){
 add('view',{line:a+' '+b,path:'file',old:'old',left:blob,right:blob,before:'abcd',after:'가😀',...fields});
}
for(const data of ['',a+'\n'+b+'\nbad\n',(a+'\n').repeat(2000),(a+'\n').repeat(2001)]){
 add('rev',{data,total:'5005\n',success:true});
}
add('rev',{data:(a+'\n').repeat(2001),total:'xx',success:false});
for(const data of ['',b+' commit   refs/heads/main\n'+c+' tag '+d+' commit refs/tags/v2',b+' commit   refs/remotes/o/HEAD\n'+a+' commit   refs/heads/duplicate','bad tag '+b+' tree refs/tags/t\n'+c+' commit   refs/remotes/o/가']) add('tips',{data});
const remote='refs/remotes/origin/main',sym='refs/remotes/origin/HEAD';
const refs=(track,push=remote)=>[[sym,b,'commit',remote],[remote,b,'commit',''],['refs/heads/M.a',a,'commit','',sym,track,push,'ahead 2']].map(v=>v.join(z)).join('\n');
const config='Branch.M.a.Remote\norigin\0branch.M.a.Merge\nrefs/heads/main\0';
for(const fields of [{},{data:refs('gone','')},{data:refs('behind 2001')},{data:'',settings:'',names:''},{data:'',settings:'',names:'one\n'},{data:'',settings:'',names:'a\norigin\n'},{data:'',settings:config+'push.default\nupstream\0remote.pushDefault\nabc\0'},{data:'',settings:config+'branch.M.a.pushRemote\nx\0'},{data:refs('ahead 10','refs/remotes/a/b/test'),names:'a\na/b\n'}]){
 add('summary',{branch:'M.a',data:refs('ahead 2, behind 1'),names:'origin\n',settings:config,total:'14',...fields});
}

for(const fields of [{},{data:'true\n한글/\n'},{data:'true'},{code:128,err:'DUBIOUS OWNERSHIP'},{absent:true},{data:'false\n'}]) add('repo',{data:'true\n\n',...fields});
for(const fields of [{},{data:'  '},{code:1},{cut:true},{timeout:true},{data:'hello'},{data:b}])add('line',{data:' '+a+'\n',...fields});
for(const path of ['a','a/b','../x','x/','C:/folder','a\\b','a\0b','한글'.repeat(2048),'😀'.repeat(2049),'']) add('path',{path});
add('issue',{action:'list',code:128,err:'x'.repeat(299)+'😀',line:a+' '+b});
for(const action of ['list','follow','meta','diff','parents','blob']){
 for(const err of [' ','\n 한글😀\n more','x'.repeat(401)])add('issue',{action,code:128,err,line:a+' '+b});
}
for(const action of ['list','follow','meta','diff','blob']){
 for(const fields of [{cut:true},{cut:true,timeout:true}])add('issue',{action,code:0,err:'',line:a+' '+b,...fields});
}
for(const fields of [{},{head:''},{head:'bad'},{skip:-1},{skip:10000001},{start:b},{start:b,total:'-1'},{start:'oops'},{type:'blob'},{prior:[]},{prior:[a,'oops']},{prior:[a,b,a]},{prior:[a]},{prior:[b,a]},{prior:Array(2001).fill(a)}]){
 add('probe',{skip:0,head:a,start:'',type:'commit',total:'15',data:b+' commit   refs/heads/x\n',...fields});
}

for(const fields of [{},{cached:false},{cached:false,counts:'3\t  7\n'},{cached:false,counts:'-1 2'},{cached:false,counts:'x'},
 {data:refs('ahead 3').replace('ahead 2','')},{data:refs('gone','')},{data:'',settings:'',names:''},
 {inOk:false,outOk:false},{incoming:(a+'\n').repeat(2001)},{outgoing:(b+'\n').repeat(2002)},
 {data:refs('behind 1').replace(b+'\0commit\0\n',b+'\0tag\0\n')},
 {data:refs('ahead 1','refs/remotes/origin/Main')}]){
 add('sets',{cached:true,branch:'M.a',data:refs('ahead 2, behind 1'),names:'origin\n',settings:config,
  upstream:remote,push:remote,upId:c,pushId:c,counts:'2 1',incoming:c+'\n',outgoing:a+'\n'+d+'\n',inOk:true,outOk:true,inTotal:'3000',outTotal:'4000',...fields});
}
for(const fields of [{},{base:''},{shown:b},{shown:'bad'},{data:refs('gone','')},{data:'',settings:'',names:''}]){
 add('related',{branch:'M.a',data:refs('ahead 2, behind 1'),names:'origin\n',settings:config,base:'기본',shown:c,...fields});
}
for(const fields of [{},{total:'bad'},{total:'0'},{total:''},{cut:true},{success:false},{names:'',settings:'',push:''}]){
 add('badge',{branch:'M.a',data:'',push:remote,names:'origin\n',settings:config,total:'100\n',success:true,...fields});
}
export default cases;
