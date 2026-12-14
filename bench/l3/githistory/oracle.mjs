import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {stripTypeScriptTypes} from 'node:module';
import cases from './generator.mjs';
// Replace only the Git transport. Keep each parser and result builder from Lair.
const original=readFileSync(process.argv[2]+'/src/backend/git-history.ts','utf8').replaceAll('\r\n','\n');
if(createHash('sha256').update(original).digest('hex')!=='91e593ae73228720233ac69b4fc1a3f2acbc38d5cef4feacfd6739a35c7243c5')
 throw Error('Pinned git-history.ts mismatch');
const source=original.replace(/^import .*$/gm,'').replace(/\bexport /g,'');
const load=Function('gitRunBytes','wire','WireError',stripTypeScriptTypes(source)+
 ';return {list,detail,fileHistory,commitFile,revSet,resolveTips,readBranchRefs,syncSummary,syncSets,badgeUnpushed,gitLine,headOid,refOid,checkedPath,repoState,blobSide}');
const bytes=x=>Buffer.from(x??'');
async function expected(c){
 let side=0;
 const api=load(async(folder,args)=>{
  const ok=(data,overflow=false,code=0)=>({code,stdout:bytes(data),err:'',overflow});
  const failure={...ok(c.data,c.cut,c.code),err:c.err??'',timedOut:c.timeout};
  if(c.kind==='repo' || c.kind==='line'){if(c.absent)throw Error('missing');return failure}
  if(c.kind==='issue'){
   const op=args[0]==='log'?(args[1]==='-1'?'meta':args[1]==='--follow'?'follow':'list')
    :args[0]==='diff-tree'?'diff':args[0]==='rev-list'?'parents':args[1]==='blob'?'blob':'';
   if(op===c.action)return failure;
   if(args[1]==='--batch-check')return ok('ab blob 3');
  }
  if(['sets','related','badge'].includes(c.kind)){
   if(args[0]==='rev-parse'){
    if(args[1]==='--symbolic-full-name')return ok(args[2]==='@{upstream}'?c.upstream:c.push);
    return ok(args.at(-1).startsWith('refs/remotes/origin/main^')?c.upId:c.pushId);
   }
   if(args[0]==='show-ref')return ok(c.shown);
   if(args[0]==='rev-list'){
    if(c.kind==='badge')return ok(c.total,c.cut,c.success?0:1);
    if(args.includes('--left-right'))return ok(c.counts);
    const outgoing=args.includes('HEAD')&&args.indexOf('HEAD')<args.indexOf('--not');
    if(args.includes('--count'))return ok(outgoing?c.outTotal:c.inTotal);
    return ok(outgoing?c.outgoing:c.incoming,false,(outgoing?c.outOk:c.inOk)?0:1);
   }
  }
  switch(args[0]){
   case 'rev-parse':return args[1]==='--is-inside-work-tree'?ok('true\n'+(c.prefix??'')+'\n'):ok(c.head??c.oid);
   case 'log':return args[1]==='-1'?ok(c.meta,c.metaCut):ok(c.data,c.cut);
   case 'diff-tree':return ok(c.changed,c.kind==='detail' && c.cut);
   case 'cat-file':
    if(args[1]==='-t')return ok(c.type??'commit');
    if(c.kind==='view'){
     const check=args[1]==='--batch-check';
     const right=check?(c.line===c.oid||side++>0):args[2].startsWith(c.oid+':');
     const status=c[(right?'right':'left')+(check?'Info':'Blob')]??{};
     return {...ok(check?(right?c.right:c.left):(right?c.after:c.before),status.cut,status.code),err:status.err??'',timedOut:status.timeout};
    }
    return ok(args[2].startsWith(c.oid+':')?c.after:c.before);
   case 'rev-list':
    if(args.includes('--parents'))return ok(c.line);
    if(args.includes('--count'))return ok(c.total,false,c.success===false?1:0);
    return ok(c.data);
   case 'for-each-ref':return ok(c.data);
   case 'config':return ok(c.settings);
   case 'remote':return ok(c.names);
   default:throw Error(args.join(' '));
  }
 },key=>key,class extends Error{constructor(key,text){super(key);this.text=text}});
 if(c.kind==='repo')return api.repoState('');
 if(c.kind==='line')return [await api.gitLine('',[]),await api.headOid(''),await api.refOid('','test')];
 if(c.kind==='path'){try{api.checkedPath(c.path);return true}catch{return false}}
 if(c.kind==='issue'){
  try{
   const r=c.action==='list'?await api.list('',{skip:0}):c.action==='follow'?await api.fileHistory('','file'):
     c.action==='blob'?await api.blobSide('',c.oid,'f'):await api.detail('',c.oid);
   return [r.reason??r.incomplete,r.reasonI18n??r.incompleteI18n??''];
  }catch(e){if(e.text)return [e.text,e.message];throw e}
 }
 if(c.kind==='probe'){
  try{return await api.list('',{skip:c.skip,oid:c.start||undefined,scope:c.prior?'all':undefined,tips:c.prior,probe:true})}
  catch(e){if(e.text)return e.message;throw e}
 }
 if(c.kind==='list')return api.list('',{skip:0});
 if(c.kind==='detail'){
  try{return await api.detail('',c.oid,c.wanted||undefined)}
  catch(e){if(e.text)return e.message.split('.').at(-1);throw e}
 }
 if(c.kind==='follow')return api.fileHistory('',c.path);
 if(c.kind==='view')return api.commitFile('',c.oid,undefined,c.path,c.old);
 if(c.kind==='rev')return api.revSet('',[]);
 if(c.kind==='tips')return api.resolveTips('','all',c.oid,undefined,{});
 if(c.kind==='badge')return (await api.badgeUnpushed('',c.branch,c.push))??null;
 if(c.kind==='sets' && !c.cached)return api.syncSets('',c.branch,{refs:Promise.resolve(undefined)});
 const refs=await api.readBranchRefs('',c.branch);
 if(c.kind==='sets')return api.syncSets('',c.branch,{refs:Promise.resolve(refs)});
 if(c.kind==='related')return api.resolveTips('','related',c.oid,c.base,{refs:Promise.resolve(refs),branch:Promise.resolve(c.branch)});
 const {remoteRefs,upstream,upstreamTrack,push,pushTrack}=refs;
 return [{remoteRefs,upstream,upstreamTrack,push,pushTrack},await api.syncSummary('',c.branch,{refs:Promise.resolve(refs)})];
}
writeFileSync('work/cases.json',JSON.stringify(cases));
writeFileSync('work/expected.json',JSON.stringify(await Promise.all(cases.map(expected))));
