"""Hand mutants in work only; verifier rejection or exact fixture-output kill."""
import sys
sys.dont_write_bytecode=True
import json, os, shutil
from pathlib import Path
import test_impl as t

ASSISTANT_TEXT = ''' {
      let tx: i64 = crate::entry::string_id(doc, j, "text");
      if tx < -1 { return false; }
      if tx >= 0 {
        // hand answer'''

MUTANTS=[
 ('human-role','entry.pruv','string_is(doc, ty, "user") != 1','string_is(doc, ty, "assistant") != 1'),
 ('provenance','entry.pruv','string_is(doc, provenance, "real_user")','string_is(doc, provenance, "tool")'),
 ('human-thought','entry.pruv','if thought == 1 { return Block::Ignore; }','if thought == 0 { return Block::Ignore; }'),
 ('custom-title','entry.pruv','"subtype", "custom_title"','"subtype", "other"'),
 ('assistant-thought','import.pruv','if v == 1' + ASSISTANT_TEXT,'if v == 0 && crate::access::kind(doc, j) == 6' + ASSISTANT_TEXT),
 ('function-call','import.pruv','"functionCall"','"absentCall"'),
 ('model','import.pruv','event.c), 0, "model"','event.c), 0, "absentModel"'),
 ('chain-cut','chain.pruv','lost = true; done = true;','lost = false; done = true;'),
 ('chain-filter','chain.pruv','return Chain { active: active, cut: lost, bad: false };','return Chain { active: false, cut: lost, bad: false };'),
 ('leaf-parent','chain.pruv','let active: bool = at >= 0;','if at >= 0 && index.slots[at + 2] >= 0 && index.slots[at + 3] >= 0 && index.slots[at + 3] <= len(index.arena) - index.slots[at + 2] { let w: i64 = newest(index.arena, index.slots[at + 2], index.slots[at + 3], index.heads, index.slots); if w >= 0 { at = w; } } let active: bool = at >= 0;'),
 ('last-title','import.pruv','best = move text; has_title = true;','if !has_title { best = move text; } has_title = true;'),
 ('turn-cap','pkgs/turns/turns.pruv','if avail > 200 { avail = 200; }','if avail > 199 { avail = 199; }'),
]

def main():
 g=t.configure();base=t.WORK/'mutants';base.mkdir(exist_ok=True);report=[]
 flags=['--rust-extern',f'pruv_str={t.WORK / "libpruv_str.rlib"}','--rust-search',str(t.WORK)]
 manifest=json.loads((t.HERE/'q_root.pruv.json').read_text())
 fixtures=sorted((t.HERE/'fixtures').glob('*.jsonl'));expected=[json.loads(f.with_suffix('.expected.json').read_text()) for f in fixtures]
 for name,file,old,new in MUTANTS:
  w=base/name;shutil.rmtree(w,ignore_errors=True);w.mkdir(exist_ok=True)
  for p in t.HERE.glob('*.pruv'):shutil.copy2(p,w/p.name)
  # manifest copy next to the root: dependency paths are relative to the manifest, so point them at the real packages
  mutated=json.loads(json.dumps(manifest))
  for dep in mutated.get('dependencies',{}).values():dep['path']=os.path.relpath((t.HERE/dep['path']).resolve(),w.resolve())
  (w/'q_root.pruv.json').write_text(json.dumps(mutated)+'\n')
  if file.startswith('pkgs/'):
   # package mutant: copy that package next to the root and point the root manifest at the copy
   pk=file.split('/')[1];src=t.HERE.parent/'pkgs'/pk;dst=w/'pkgs'/pk;shutil.copytree(src,dst)
   pm=json.loads((dst/'pruv.json').read_text())
   for dep in pm.get('dependencies',{}).values():dep['path']=os.path.relpath((src/dep['path']).resolve(),dst.resolve())
   (dst/'pruv.json').write_text(json.dumps(pm)+'\n')
   mutated['dependencies'][pk]['path']=os.path.relpath(dst.resolve(),w.resolve())
   (w/'q_root.pruv.json').write_text(json.dumps(mutated)+'\n')
  p=w/file;s=p.read_text();assert s.count(old)==1,(name,s.count(old));p.write_text(s.replace(old,new))
  c=g.compile_pruv('rs',str(w/'q_root.pruv'),str(w),'rust',flags+['--manifest',str(w/'q_root.pruv.json')])
  (w/'compile.json').write_text(json.dumps(c,default=str,indent=2))
  row={'name':name,'file':file,'old':old,'new':new}
  if c['rc']:
   detail=str(c.get('errors') or c.get('stderr'))
   # A parser/tool error is not credited as a semantic kill.
   row.update(result='verifier-rejected' if any(x in detail.lower() for x in ['ensures','invariant','verification','unproved','timeout']) else 'build-error',detail=detail[-2000:])
  else:
   host=w/'main.rs';host.write_text((t.HERE/'host.rs').read_text().replace('@SOL@',c['rs']));exe=w/'runner'
   t.run([g.RUSTC,'-O','--edition','2021',host,'-o',exe,'--extern',f'pruv_str={t.WORK / "libpruv_str.rlib"}'])
   actual=[json.loads(x) for x in t.run([exe]+fixtures).splitlines()]
   kills=[f.stem for f,a,b in zip(fixtures,actual,expected) if a!=b]
   row.update(result='differential-killed' if kills else 'survived',fixtures=kills)
   if not kills and name=='leaf-parent':
    row['reason']='Fixed fixtures lack a later metadata entry duplicating the actual leaf UUID with a different parent; generated cases use unique UUIDs.'
  report.append(row);(base/'report.json').write_text(json.dumps(report,indent=2));print(name,row['result'],flush=True)
 return int(any(x['result']=='build-error' for x in report))
if __name__=='__main__':raise SystemExit(main())
