// Pure synthetic layouts. No saved windows or user identifiers.
const group = (nodes, dir = 'h') => dir + '[' + nodes.join(',') + ']';
const plus = n => group(Array(n).fill('+'));
function spine(depth, weighted = false) {
  let text = '1';
  while (depth-- > 0) text = weighted ? 'h[19:+,1:' + text + ']' : 'v[+,' + text + ']';
  return text;
}

export function* cases() {
  yield ['1',1,'leaf'];
  yield ['h[1,2,v[3,+]]',3,'nested'];
  yield ['v[1:h[2:2,3:+],4:v[+,1],2:3]',3,'weighted'];
  yield [spine(15,true),1,'precision'];
  yield ['h[1, 2:v[3,+]]',3,'mixed'];
  for (const text of ['', ' ', '+', '++', '0','01','00000000001','2','-1','1.0','1e0','１','٢',
    '\0','한글','🧩','\ud83d\udcbb[1,2]','v[]','v[ ]','v[1]','h[+,]','h[,1]','h[1,,+]','H[1,+]',
    'h[1,2]x','v[1 2,3]','h[1,1]','h[1,3]','h[2,+]','h[2,1]','v[1,+,2,+]','h[0:+,1:1]',
    'h[2:1,+]', 'h[1,1:+]', 'v[+,+]', 'v[1:1,1:2,1:3]', 'h[01:01,02:+]',
    'h[h[1,2],h[3,4]]','h[1,h[2,h[3,4]]]','v[h[1,+],v[2,+]]','h[\u00851,+]',
    'h[1,\u200b+]','h[1,한글]', 'v[1,🙂]', 'h[1,2', 'h(1,2)', '1:2']) {
    for (let n=0;n<=4;n++) yield [text,n];
  }
  for (const c of [9,10,11,12,13,32,160,0x1680,...Array.from({length:11},(_,i)=>0x2000+i),
                   0x2028,0x2029,0x202f,0x205f,0x3000,0xfeff]) {
    const sep = String.fromCodePoint(c).repeat(5);
    yield [sep + [...'h[1:1,2:+]'].join(sep) + sep,1];
    yield ['1'+sep+'2',12];
  }
  for (const n of [2,3,8,15,16,17,18,32,1000]) {
    yield [plus(n),0];
    yield [plus(n),1];
    yield [group(Array.from({length:n},(_,i)=>i+1)),n];
  }
  for (const n of [1,3,5,7,10,15,16,32,128,256]) {
    yield [spine(n),1];
    yield [spine(n,true),1];
    yield [spine(n).slice(0,-1),1];
    yield [spine(n,true),0];
  }
  yield ['\t\n \u00a0'.repeat(25000)+'1',1];
  yield ['가🙂'.repeat(25000),1];
  for (const digits of ['9007199254740990','9007199254740991','9007199254740992','9007199254740993',
    '9'.repeat(308),'9'.repeat(309),'9'.repeat(65536),'0'.repeat(65536)+'1']) {
    yield [digits,1];
    yield ['v['+digits+':1,'+digits+':+]',1];
    yield ['v[1:'+digits+',2:+]',1];
  }
  // Safe integer terms with a non-safe total. Preserve left-to-right binary64 addition.
  for (let i=0;i<64;i++) {
    const a=Number.MAX_SAFE_INTEGER-i;
    yield [group([a+':1',(a-2)+':2',(a-4)+':+', (a-5)+':3']),3];
  }
  for (const a of [498,499,500,501,9499,9500,9501,9502]) {
    yield ['v['+a+':1,'+(10000-a)+':2]',2];
    yield ['h[10000:+,'+a+':1,'+(10000-a)+':+]',1];
  }
  for (const mode of ['missing','duplicate','reverse','empty','long']) yield ['h[1,v[2,+]]',2,'-',mode];
  let seed=0xabbadaba;
  const rand = n => ((seed=(Math.imul(seed,1664525)+1013904223)>>>0)>>>8)%n;
  function layout(n, ids) {
    if (n===1) return rand(4)===0 ? '+' : String(++ids.count);
    const k = 1+rand(n-1);
    const weighted = rand(3)!==0;
    const item = m => (weighted ? String(1+rand(20))+':' : '') + layout(m,ids);
    return group([item(k),item(n-k)],rand(2)?'h':'v');
  }
  for (let i=0;i<3500;i++) {
    const ids = {count:0};
    const text = layout(2+rand(15), ids);
    yield [text,ids.count,'-',i%7===0?'reverse':'normal'];
    if (i%3===0) {
      const pos=rand(text.length);
      yield [text.slice(0,pos)+['🙂',']','+',':','0',' '][rand(6)]+text.slice(pos+1),ids.count];
    }
  }
}
