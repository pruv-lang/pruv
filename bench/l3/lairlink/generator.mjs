// Synthetic only. Empty engine tables, legacy single-field queries and all current fields.
const engines = ['codex', 'claude', '한글🌍', 'x+y', ''];
const encode = (text, kind = 'base64url') => Buffer.from(text).toString(kind);
const add = (config, name = 'demo', suffix = '') => 'lair://mcp/add?name=' + name +
  '&config=' + encode(typeof config === 'string' ? config : JSON.stringify(config)) + suffix;
const http = {url:'https://서비스.example/한글🚀', headers:{Authorization:'synthetic','X-A':''}};
const stdio = {command:'demo', args:['--example','한글🚀', 'a"b\\c', '\b\t\f\u0001'], env:{A:'synthetic', _x:''}};
const fields = n => Object.fromEntries(Array.from({length:n},(_,i)=>['X'+i,i ? '' : 'sample']));
const unsafe = Array.from({length:160},(_,i)=>String.fromCharCode(i)).join('') + '\u061c\u200e\u200f\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069';
const newLink = 'lair://new?engine=codex&folder=한글+🚀&prompt=';
export function* cases() {
  function row(raw, table = engines, smoke = '-') { return [smoke,'L',raw,table]; }
  yield ['strip','S',('abc\t\n한글😀'+unsafe).repeat(17),[]];
  yield row('lair://session/abc-123', engines, 'session');
  yield row(newLink+'A%20B+🚀'.repeat(150), engines, 'new');
  yield row(add(http), engines, 'http');
  yield row(add(stdio), engines, 'stdio');
  for (const text of ['',unsafe,'정상 🚀','\t\n\r',unsafe.repeat(300), 'z'.repeat(100000)]) yield ['-','S',text,[]];
  for (let c=0;c<256;c++) yield ['-','S','한'+String.fromCharCode(c)+'😀',[]];
  for (const n of [19998,19999,20000,20001,40000]) {
    for (const tail of ['', '🚀','a😀', '\u061cX']) {
      const text = '가'.repeat(n) + tail;
      yield ['-','P',text,[]];
      yield row('lair://new?prompt='+text);
    }
  }
  for (const raw of ['', ' ', 'not a URL', 'https:', 'http://', 'http://[bad]', 'http://example', 'https:abc',
    'abc:', 'abc://', 'mailto:x', 'ftp:///a', 'foo://a:65536', 'file:///a','file://localhost/a','file://C:/tmp',
    'lair:', 'lair:/new', 'lair:////new', 'lair://', 'lair://@', 'lair://:5','lair://a b','lair://new\\x',
    'lair://[::1]','lair://[1:2:3]','lair://%6eew','\u3000LAIR://NeW\t\n\uFEFF', 'la\tir://se\nssion/a',
    'lair://new?=a&=b', 'lair://new?&&&', 'lair://new?x&%78', 'lair://new?%ff=0&%FE=1',
    'lair://new?%70rompt=one&prompt=two','lair://new?engine=codex&engine=no',
    'lair://new?engine=&prompt=&folder=', 'lair://new?prompt=+&folder=+', 'lair://new?engine=x%2by',
    'lair://new?engine=한글🌍&prompt=x#&engine=no','lair://session/x?z&z',
    'lair://mcp/add?name=x&config=&config=','lair://mcp/add?name=X', 'lair://mcp/add?config=e30',
    'lair://new?prompt='+encodeURIComponent(unsafe), 'lair://new?prompt='+unsafe+'x',
    'lair://new?prompt='+'a'.repeat(300000)]) yield row(raw);
  for (const prefix of ['','@',':@','u@','u:p@','a@@','%20@']) {
    for (const host of ['new','SESSION','mcp','invalid','[::1]','a b','']) {
      for (const port of ['',':',':0',':80',':65535',':65536',':-1',':abc',':0000000000000000']) {
        yield row('lair://'+prefix+host+port+'/a?z=1&z=2');
      }
    }
  }
  for (const path of ['', '/', '//','/a//','/a/b','/.','/..','/%2e','/%2e%2E','/a/../b','/a/%2e./','/./add/',
    '/x/./y/../..','/x/%2E%2E/add','/a/..//','/%2F','/a+b','/a%2Bb','/%','/%x2','/%f0%80','/%ed%a0%80',
    '/%41%42%5f%2D%2e','/한글🚀','/a%00','/'+'A'.repeat(128),'/'+'A'.repeat(129)]) {
    for (const host of ['new','session','mcp']) yield row('lair://'+host+path+'?foo=bar');
  }
  for (let b=0;b<256;b++) {
    const pct = '%'+b.toString(16).padStart(2,'0');
    yield row('lair://session/a'+pct+'/');
    yield row('lair://new?folder='+pct+'+%&prompt='+pct+'%F0%9F%98%81');
  }
  for (const n of [4095,4096,4097]) for (const v of ['', '😀','가']) yield row('lair://new?folder='+'가'.repeat(n)+v);
  for (const n of [8191,8192,8193]) {
    for (const base of [newLink, 'bad://', 'lair://new?x=', 'lair://new#']) {
      yield row(base+'가'.repeat(n-base.length-2)+'🚀');
    }
  }
  for (const table of [[],['codex'],['한글🌍'],engines]) {
    for (const e of ['','codex','CODEX','unknown','한글🌍','x+y','x%2By']) yield row('lair://new?engine='+e,table);
  }
  for (const config of [null,true,[],{}, {url:'https://a',command:'b'}, {url:'https://a',args:[]},{url:'https://a',env:{}},
    {command:'a',headers:{}},{command:null},{url:42},{command:''},{command:' '},{command:'test',args:null},
    {command:'a',args:[1]},{command:'a',args:['']},{command:'a',args:['a\nb']},{command:'a',args:['a\rb']},
    {command:'a',args:['\u0000']},{command:'a',env:{a:'',A:''}},{command:'a',env:{'1A':''}},{command:'a',env:{x:0}},
    {command:'a',env:[]},{command:'a',env:null},{command:'a',env:{['__proto__']:'',constructor:'x'}},
    {url:'https://a',headers:{A:'',a:''}}, {url:'https://a',headers:{'X💡':''}}, {url:'https://a',headers:{'':''}},
    {url:'https://a',headers:[]}, {url:'https://a',headers:null}, {url:'https://a', headers:{"!#$%&'*+.^_\u0060|~-":''}},
    {command:'a',extra:[true,false,{},[null,-3.12e4,'😀']]}, {command:'a'}, {url:'https://a'}, stdio,http]) {
    yield row(add(config));
  }
  for (const header of ['HOST','Content-Length','Content-Type','Accept','mcp-session-id','MCP-Protocol-Version','accept-encoding',
    'X'.repeat(128),'X'.repeat(129),'a:b','a b','123','__proto__']) yield row(add({url:'https://a',headers:{[header]:'x'}}));
  for (const url of ['','http://example.org','https://','https://a:bad','https://a:65536','https://a?','https://a#',
    'https://u:p@x','https://@x','http://localhost','http://LOCALHOST:65535/path','http://localhost.',
    'http://127.0.0.1','http://127.1','http:2130706433','http://0177.0.0.01','http://0x7f000001',
    'http://[::1]','http://[0:0:0:0:0:0:0:1]','http://[::0.0.0.1]','http://[::ffff:127.0.0.1]',
    'http://[:::1]','http://[::2]','http://%6cocalhost','http://ｌｏｃａｌｈｏｓｔ','https://a b','https://a%20b',
    'https://127.0.0.256','https://1.2.3.08','https://1.foo','https://user@host/a','https://bad%ZZ',
    'https://例え.テスト/路径','https://😀/','https:example.org/path','file:///tmp','ftp://localhost']) yield row(add({url}));
  for (const n of [32,33]) for (const x of [{url:'https://a',headers:fields(n)},{command:'a',env:fields(n)}]) yield row(add(x));
  for (const n of [64,65]) {
    yield row(add({command:'a',args:Array(n).fill('b')}));
    yield row(add({command:'a',env:{['A'.repeat(n)]:''}}));
  }
  for (const n of [1023,1024,1025]) {
    const text = 'a'.repeat(n-2)+'😀';
    yield row(add({command:text})); yield row(add({command:'a',args:[text]}));
  }
  for (const n of [2047,2048,2049]) yield row(add({url:'https://a/'+'a'.repeat(n-12)+'😀'}));
  for (const name of ['', '+', 'a'.repeat(40),'a'.repeat(41), '😀'.repeat(20), '😀'.repeat(21), '%00+가%0A%20','%E2%80%AEok']) {
    yield row(add(stdio,name,'&dropped=1'));
  }
  for (const n of [0,1,7,8,9,10,13,31,32,126,127,128,159,160,1564,8234]) yield row(add({command:'a'+String.fromCodePoint(n)}));
  for (const text of ['\ufeff{"command":"ok"}','{"command":1,"command":"ok"}','{"command":"ok","env":{"A":"x","A":""}}',
    '{"url":"https://a","headers":{"Z":"","20":"","3":"","A":""}}','{"comm\\u0061nd":"\\ud83d\\ude80","args":["\\u0000","\\/"]}',
    '{"command":"a","x":-0.03E+12}', '{"command":"a","x":01}', '{"command":"a","x":true,}',
    '{"command":"a","x": [1,]}', '{"command":"\\q"}','{"command":"\\u0a"}', '{"command":"x"}null','{','{]', '1',' ', 'null',
    '{"command":"a","x":'+'['.repeat(1500)+'0'+']'.repeat(1500)+'}']) yield row(add(text));
  for (const encoded of ['%', 'a','====','AB=D','_w','wA','a b',encode('{"command":"x"}')+'=====',
    encode('{"command":"🚀~~~"}','base64'),encode('{"command":"x"}','base64')]) yield row('lair://mcp/add/?name=test&config='+encoded);
  // The query name expands during form serialization, possibly taking the normalized link over the limit.
  for (let n=660;n<760;n++) yield row(add({command:'x',args:[...Array(5).fill('x'.repeat(1024)), 'x'.repeat(n)]},'가'.repeat(40)));
  let seed = 421;
  function pick(xs) { seed = (Math.imul(seed,1664525)+1013904223)>>>0; return xs[(seed>>>8)%xs.length]; }
  const chunks = ['%','%2b','%C0%80','%FF','%F0%9F','%00','%26','+','=','&','\r','\t','\u202e','a','😀','한','Z','.','~','!','/','%2e','?','#',' ',':'];
  for (let i=0;i<2400;i++) {
    const payload = Array.from({length:1+i%13},()=>pick(chunks)).join('');
    yield row(pick(['lair://new?prompt=','lair://session/','lair://new?folder=',newLink,'lair://new?x&','lair://mcp/add?name=x&config='])+payload);
  }

  for (const value of ['\ud800','\udfff','😀\ud801�\udc00','한\udfffz','\ud800\ud800\udc00']) {
    yield row(add({command:value,args:[value,'x'+value],env:{A:value}}));
    yield row(add({url:'https://a/'+value}));
  }
  for (const label of ['xn--e28h','xn--bcher-kva','xn--n3h','xn--a','xn--','xn--a-','xn--foo','example','a\u200e','a\u2066']) {
    yield row(add({url:'https://'+label+'.example'}));
  }
  yield* mixedAuthorities();
}

// Reproducible mixes of host syntax, bidi controls, encodings and special schemes.
function* mixedAuthorities() {
  let seed=174612;
  const get = a => a[((seed=(Math.imul(seed,1664525)+1013904223)>>>0)>>>8)%a.length];
  const host=['new','NEW','mcp','session',' ','%61','%','a','/','?','@',':','@','@:',':@','@a',':0','@new','%20','[',']','\\','>','<','^','|','#','\0','\x0F','[::1]',':12','1.2','.', '3','가','🌿','。','０','\u00a0','\u061c','\u200b','\u200c','\u202e','\u2069','\ufeff','xn--','xn--a','K','②','%00','%c0','...','%2e'];
  const mix = a => Array.from({length:1+get([0,1,2,3,4,5,6])},()=>get(a)).join('');
   for(let i=0;i<26000;i++) {
     const raw=get(['lair://','lair://','lair://','other://','https://','file://'])+mix(host)+get(['/','/id','?x','']);
     yield ['-','L',raw,[]];
   }
   for(let i=0;i<10000;i++) yield ['-','L',add({url:'https://'+mix(host)+'/ok'},'x'),[]];
   for(let i=0;i<1500;i++) yield ['-','L','lair://new?prompt='+mix(host)+'%ff'+mix(host),[]];
   for(let i=0;i<1500;i++) yield ['-','L',add({command:mix(host),args:[mix(host),mix(host)]},'x'),[]];
}
