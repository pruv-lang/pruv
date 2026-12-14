// Only synthetic memory files. The public input has no version field.
const ticks = '\x60\x60\x60';
const bullets = n => Array.from({length: n}, (_, i) => '- 항목 ' + i + ' 🧪').join('\n');
const list = bullets(201);
const fence = 'outside\n' + ticks + 'markdown\n## 기억\n- REDACTED\n' + list + '\n' + ticks + '\ntail';
const rows = Array.from({length: 180}, (_, i) => ({
  value: 'last', fact: 'fact', text: 'text', content: 'content', memory: '메모 ' + i + '\n' + i
}));

export function* cases() {
  yield [list, 'list'];
  yield [fence, 'fence'];
  yield [JSON.stringify({' 제목 ': rows}), 'json'];

  for (const input of [
    'a \x00\u2029b', 'a\u2028\x01\u2029b', 'a\t \n  \t\u0085  \u2029b',
    JSON.stringify(['a\n\x00\nb', 'a\r\n  b', 'a  b']),
    '{"k": "old","k": [], "x": {"fact":"a","value":"b","fact":false}}',
    '[' + JSON.stringify(Object.fromEntries(Array.from({length:60}, (_, i) => [i % 2 ? 'k' + i : i, String(i)]))) + ']',
    '{' + Array.from({length:64}, (_, i) => '"' + (i % 3 ? 64-i : 'k' + i) + '":"' + i + '"').join(',') + '}',
    '', ' ', '\t\r\n', '\r\r\n\n\r', '\0\x1f', '\ufeff', 'plain', '여러 줄\n한 문단\n\n둘째',
    '---\nname: data\nversion: 1\n---\n\n# body\n- first\n - second\n  - sub',
    '# a\n- same\n# b\n- same\n- same\t\n- same\0', '# a\n# ###\n- cleared',
    '## \t ###\n**empty**\n__**__：\n알림', '###\n##no space\n####### title\n#\tname###\nitem',
    '**bad ** inner**\n** **\n__bold__:\n___x___\nitem', ':\n：\na:b:\nname：\n- label:',
    '[unknown]\n[UNKNOWN] —\n- [unknown]:\n[unknown]::', '[2024-09-09 10:00]\n[2020/01/02T01:02:03Z]',
    'a\n---\nb\n–––\nc\n===\nd\n___\ne\n***\nf\n———\ng\n-=-\nh',
    'a\nb\n\n\n\n\nc\n\rd\r\r\ne', '가\n\n가', 'e\u0301\n\né',
    ticks, ticks + '\n' + ticks, 'inline ' + ticks, '~~~text\n\n~~~', '~~~\n  one\n~~~ trailing\n~~~',
    'top\n~~~\nabc\n~~~', 'top!\n~~~\nabc\n~~~', '한글\n~~~\nab\n~~~', '😀\n~~~\nab\n~~~\n',
    '~~~\nabc\n~~~\n~~~\ndef\n~~~', '~~~\n\n~~~\n~~~\n~~~\n~~~\nA\n~~~',
    '~~~\n' + ticks + '\n- entry\n' + ticks + '\n~~~', '~~~json\n["kept", "next"]\n~~~',
    '~~~\n  - no closing fence\n  - continuation', '- ' + 'a'.repeat(1998) + '\n  - 🧪x\n  next',
    '[1,2,3]', '[]', '{}', '{"text":"single"}', '{"a":"b","c":["d",null,{},[]]}',
    '[{"memory":null,"value":"yes"}]', '["","\\t","\\u0000"]', '{" ":["item"],"x":{"x":"v"}}',
    '{"2":"a","1":"b","01":"c","z":"d","0":"e","4294967294":"x","4294967295":"y"}',
    '{"A":"old","B":"mid","\\u0041":"new"}', '[{"memory":"one","memory":false,"text":"two"}]',
    '[{"3":"x","2":"y","01":"z","__proto__":"p","key":"   ","a":{},"b":false}]',
    '["\\uD83E\\uDDEA","\\uAC00","\\u0000","\\b\\f\\r\\n\\t\\/\\\\\\""]',
    '["first",true,null,false,-0,1.2,3e-9,4E+2,1e999,{"fact":"last"}]',
    '["kept",' + '['.repeat(5000) + 'true' + ']'.repeat(5000) + ']',
  ]) yield [input];

  for (const n of [199, 200, 201, 202]) {
    yield [bullets(n)];
    yield [bullets(n) + '\n- 항목 0 🧪\n- \x01'];
    yield [JSON.stringify(Array.from({length: n}, (_, i) => String(i)))];
  }
  for (const n of [799, 800, 801, 802]) {
    yield [JSON.stringify([...Array(n).fill('same'), {custom:'one', extra:'two'}, 'last'])];
  }
  for (const n of [39, 40, 41, 79, 80, 81, 199, 200, 201, 1999, 2000, 2001]) {
    for (const c of ['a', '한', '😀']) {
      const s = c.repeat(Math.floor(n / c.length)) + 'x'.repeat(n % c.length);
      yield [s + '：\n- item'];
      yield ['# ' + s + '🧩\n- item'];
      yield [JSON.stringify({[s + '🧩']: [s + '😀b', s + '🧩b']})];
      yield ['- ' + s + '\n  • text\n- ' + s + '😀z'];
      yield ['- ' + s + ': <REDACTED>'];
      yield ['- complete set' + s.slice(12)];
    }
  }
  for (const n of [262143, 262144, 262145]) yield ['한'.repeat(n)];
  for (const v of ['no STORED memories','No saved memories','저장된 기억이 없습니다','complete LIST','전부입니다',
    '모두입니다','redacted','***REDACTED***','A: [redacted]','a：REDActed','a:b:redacted','a:1redacted',
    'redacted x', 'redacted 한','redactedᄀ','é redacted 🧪','redacted:REDACTED','note:', 'note：']) yield ['- ' + v];

  for (const suffix of [',]', ' 0]', ',1.]', ',+1]', ',-]', ',01]', ',.4]', ',1e]', ',1E+]', ',nullx]',
    ',TRUE]', ',[}', ',{"a":1,}]', ',{"a" "b"}]', ',{a:1}]', ',"\\g"]', ',"\\u12"]', ',"\x01"]',
    ',"a\nb"]', ',"unfinished', ']', ']garbage', ']\n{}', ']\ufeff', ',\u00a0false]']) yield ['["ok"' + suffix];
  for (const name of ['memory','content','text','fact','value','title','', 'other']) {
    for (const v of ['','ok','a\tb','a\nb','a \r\n  b','a\u2028b','a\u2029b','가😀',false,0,null,[],{}]) {
      yield [JSON.stringify([{[name]:v, fallback:'test', meta:{key:'deep'}}])];
    }
  }
  for (const space of [' ', '\t', '\ufeff', '\u00a0', '\u1680', '\u2003', '\u2028', '\u2029', '\u202f',
    '\u205f', '\u3000', '\u0085', '\u200b', '\x0b', '\f']) {
    for (const prefix of ['-','*','•','1.','001)','1234.','[unknown]','[2019]','[123]','[1t z]','#','###']) {
      yield ['start\n' + space + prefix + ' item\n' + space.repeat(2) + prefix + ' nested\n' + prefix + space + 'end'];
    }
  }
  for (let n = 0; n < 34; n++) yield ['a\n[1' + '0'.repeat(n) + ']date'];

  let seed = 0x5ac287c;
  const next = n => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) % n);
  const pick = a => a[next(a.length)];
  const fragments = ['x', '한글', '😀', '\r','\n','\u2028','\u2029','\t','\x01','\0','\u0085','\u009f','\ufeff',
    ' ','  ','　','e\u0301','"','\\','[unknown]','REDACTED',':','：','•','-','—','**','__','###','\x7f'];
  const randomText = () => Array.from({length:next(35)}, () => pick(fragments)).join('');
  for (let i = 0; i < 1800; i++) {
    const lines = Array.from({length:1+next(24)}, () =>
      pick(['',' ','  ','\t','\t\t','\ufeff','　']) +
      pick(['','- ','* ','•\t','1. ','# ','## ','***','[unknown] – ','[2024-06-03] ',ticks,'~~~','**','__']) +
      randomText() + pick(['','：',':','###','**','__','\t','\r']));
    yield [lines.join(pick(['\n','\r','\r\n','\n\n']))];
  }
  for (let i = 0; i < 900; i++) {
    const values = Array.from({length:1+next(15)}, () => pick([
      randomText(), {[pick(['memory','content','text','fact','value','old'])]:randomText(), note:randomText()},
      {a:randomText(), b:randomText(), '3':'three'}, false, null, [randomText()],
    ]));
    const data = JSON.stringify(i % 2 ? values : {[randomText()]: values, '1':'one'}, null, i % 3);
    yield [data];
    if (i % 3 === 0) yield [data.slice(0, -1)];
  }
}
