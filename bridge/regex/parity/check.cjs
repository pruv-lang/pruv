const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const path = require('node:path');
const {bind,encode,decode,join} = require('../index.cjs');
const known = require('./known_diffs.json');
const root = path.resolve(__dirname, '../target/parity');
const native = require(path.join(root,'regex.node'));
const api = bind(native);
const versions = process.versions;
assert.equal(versions.electron || versions.node, versions.electron ? '44.12.1':'26.4.0');
console.log(versions);
const cases = [];
function add(p,f,t,i=0,tpl="$$:$&:$1:$01:$10:$00:$0:$<x>:$<missing>:$"+String.fromCharCode(96)+":$'",lane='hand') {
  for (const op of ['exec','replace',...(f.includes('g')?['matchAll']:[])])
    cases.push({op,p,f,t,i,tpl,lane});
}
for (const [p,f] of [['.','g'],['.','gu'],['.','uy'],['.','guy'],['.','s'],['^a','gm'],['','g'],['','gu'],
    ['(?<x>a)?(b)','g'],['(?<x>a)|(?<x>b)','g'],['(?i:a)',''],['[a-z&&[^b]]','v'],['s','i'],['s','iu'],
    ['k','i'],['ß','iu'],['\\u{61}',''],['😀',''],['\ud800','u'],['(?<=a)b',''],['(a)(b)()()()()()()()()','g']])
  for (const t of ['a😀b','😀','ab','b','\ud800','\udc00','\nA','ſ','K','ß',''])
    for(const i of [0,1]) add(p,f,t,i);
add('(?:(?:a?a){2})+a','','aaa');
add(',\\;','',',;');
for(const d of known) add(d.pattern,d.flags,d.text,0,'$<z>');
for(const f of ['gg','uv','q']) add('a',f,'');
add('(','','');
add('a','gy','a',9);
add('(?<x>a)','g','ab',0,'$<x>$<bad>$<$1$');
add('(?<x>a)','g','a',0,'$<'.repeat(4096)+'$&');
add('a','g','a',0,'$<'.repeat(4096)+'$&>');
add('(?<longCapture>a)','gu','aa',0,'$<longCapture>');
let seed = 0x4b04;
function pick(xs) {
  seed = (Math.imul(seed,1664525)+1013904223)>>>0;
  return xs[(seed>>>8)%xs.length];
}
const atoms = ['a','b','(.)','[ab]','[^b]','(?:a|b)','(?<x>b)','(?=a)','^','$','ſ','K','😀','\ud83d','\ude00','\\w'];
for(let j=0;j<20000;j++) {
  const a = pick(atoms);
  const p = a + (['^','$','(?=a)'].includes(a)?'':pick(['','+','?','*?','{0,2}'])) + pick(['','b','(a)?','[ab]']);
  const f = pick(['g','gy','gi','gu','giu','gs','gmu','gv','guy']);
  const t = Array.from({length:pick([0,1,3,5,9])},()=>pick(['a','b','😀','\ud83d','\ude00','\ud800','ſ','K','\n'])).join('');
  cases.push({op:pick(['exec','matchAll','replace']),p,f,t,i:pick([0,1,2]),tpl:pick(['$1$2','$$$&','$<x>','$09:$0:$11']),lane:'fuzz'});
}
function normalize(m) {
  if(!m) return null;
  return [[...m],m.index,m.groups,[...m.indices],m.indices.groups];
}
function oracle({op,p,f,t,i,tpl}) {
  let r;
  try { r = new RegExp(p,f+'d'); } catch { return 'syntax'; }
  r.lastIndex=i;
  if(op==='exec') return [normalize(r.exec(t)),r.lastIndex];
  if(op==='matchAll') return Array.from(t.matchAll(r),normalize);
  return t.replace(r,tpl);
}
const counts = {}, diffs = {};
let failures = 0;
for(let base=0;base<cases.length;base+=1000) {
  const chunk=cases.slice(base,base+1000);
  const args=chunk.map(({p,f,t,i,tpl})=>[encode(p),encode(f),encode(t),i,1000000,encode(tpl)]);
  const input=chunk.map(({op},j)=>[op,...args[j]].join('|')).join('\n')+'\n';
  const lines=execFileSync(path.join(root,'target/release/compare'+(process.platform==='win32'?'.exe':'')),{input,encoding:'utf8',maxBuffer:64000000}).trim().split('\n');
  assert.equal(lines.length,chunk.length);
  chunk.forEach((c,j)=>{
    const {op,p,f,t,tpl,lane}=c;
    const rows=JSON.parse(lines[j]);
    assert.deepEqual(native[op==='replace'?'replaceText':op](...args[j].slice(0,op==='replace'?6:5)),rows);
    const want=oracle(c);
    const got=rows[0]===3?'syntax':rows[0]>1?{status:rows[0]}:op==='replace'?join(rows,t,tpl):op==='exec'?[normalize(decode(rows,t)[0]),rows[1]]:decode(rows,t).map(normalize);
    counts[lane]=(counts[lane]||0)+1;
    if(!require('node:util').isDeepStrictEqual(want,got)) {
      const d=known.find(d=>d.pattern===p&&d.flags===f&&d.text===t&&d.expected[op] && JSON.stringify([want,got])===JSON.stringify(d.expected[op]));
      if(d) diffs[d.issue]=(diffs[d.issue]||0)+1;
      else if(failures++<10) console.error(JSON.stringify({c,want,got}));
    }
  });
}
console.log({counts,diffs,failures});
assert.equal(failures,0);
async function checks() {
  assert.throws(()=>bind(native,100).test('(a+)+$','','a'.repeat(50)+'b'),{status:2});
  assert.deepEqual(api.test('a','g','ba'),{matched:true,lastIndex:2});
  assert.deepEqual(api.match('.','gu','a😀'),['a','😀']);
  assert.equal(api.replaceAll('a','g','aa','x'),'xx');
  const flag=new native.PruvCancel();
  assert.equal(await api.replaceCancel(flag,'a','g','aa','x'),'xx');
  flag.cancel();
  await assert.rejects(api.matchAllCancel(flag,'a','g','aa'),{status:4});
  await assert.rejects(api.replaceCancel(AbortSignal.abort(),'a','g','aa','x'),{status:4});
}
checks().catch(e=>{ console.error(e); process.exitCode=1; });
