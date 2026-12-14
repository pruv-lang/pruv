function action(name, doc, keys = ['SessionID', '내용', 'Étoile', '🔑']) {
  const [channel, kind] = name.split('.');
  return {
    name, channel, kind, doc, ai: 'view',
    params: {
      type: 'object',
      properties: Object.fromEntries(keys.map(key => [key, {type: 'string', description: '입력'}])),
      required: keys.slice(0, 1),
      variants: [{when: {mode: 'preview'}, required: keys.slice(0, 1), optional: keys.slice(1)}],
    },
  };
}

export function* catalogs(real) {
  const old = {name: 'request.old', channel: 'request', kind: 'old',
               params: {type: 'object', properties: {}}};
  yield ['none', [], 'en'];
  yield ['one', [action('notes.read', 'hello 세상')], 'ko'];
  const names = ['request.rename-session', 'request.send', 'app.restart',
    'screen.İΣ', 'notes.🐣', 'notes.\uE000', 'notes.한글', 'notes.\uFFFF',
    'changes.한글-test', 'bridge.a-b', 'changes.b-a', 'bridge.a--b',
    'notes.\\"\n\t\f\r\b\x01', 'boards.HELLO', 'request.ÉCOLE', 'app.hello'];
  const edge = names.map((name, i) => action(name, i % 2 ? '한글 TEST HELLO a École' : '한글 ΟΣ 🐣 İ A b e\u0301'));
  edge.push(old, action('notes.empty', '', []), action('request.long', '토큰'.repeat(18000) + '끝', ['Long'.repeat(900)]));
  yield ['edge', edge, 'ko'];
  yield ['edge-en', edge, 'en'];
  yield ['real', real, 'en'];
  const channels = ['notes', 'request', 'screen', 'bridge', 'app', 'history'];
  yield ['large', Array.from({length: 4096}, (_,i) => action(
    channels[i%6] + '.item-' + String(4095-i).padStart(4,'0'),
    i%7 ? 'find 세션 🐣' : 'a-b HELLO 찾기', ['ItemId', '그룹'+i%23])), 'ko'];
}

export function* queries(label, entries, render) {
  const basic = ['', ' ', '\t\n\ufeff\u00a0', ',.;:/·\'"()', '\u0085', 'missing',
    '한글 TEST', 'a-b', 'a-a-b', 'a-b a-c b', '--a--', 'a b-a', 'a a', 'a-b a-b', 'A',
    '🐣', '🔑', 'hello', 'ΟΣ', 'σ', 'İ', 'école', 'e\u0301', 'ÉTOILE', 'item',
    'SESSIONID', 'request.', 'request.rename-session', 'reNa', 'Session 한국어',
    'send·세션,NAME', '한글/TeSt', 'hello\0a', '찾기', '토큰'.repeat(1300), '끝', 'LongLong'];
  if (label === 'edge') basic.push('a-'.repeat(10000) + 'a');
  for (const query of basic) yield [query];
  for (const query of [' ', 'hello', 'item', '세션', 'request', 'a', '한글', 'find']) {
    for (const channel of ['', 'request', 'notes', 'unknown']) {
      for (const offset of [0, 1, 20, entries.length, entries.length+50]) {
        yield [query, channel, offset];
      }
    }
  }
  for (const query of [' ', 'item', 'a', '세션']) {
    for (const bytes of [2, 40, 85, 116, 200, 370, 600, 8192]) {
      yield [query, '', 0, 2, bytes];
      yield [query, 'request', 0, 3, bytes];
    }
  }
  if (label === 'one') {
    const size = 3 + Buffer.byteLength(render(entries[0]));
    for (const x of [-1,0,1]) yield ['read','',0,1,size+x];
  }
  for (const e of entries.slice(0, label === 'large' ? 20 : entries.length)) {
    yield [e.name];
    yield [e.kind.slice(0, 4),e.channel];
  }
}
