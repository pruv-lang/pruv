// Each row exercises all five exports. No stored schema or versioned input.
const tick = String.fromCharCode(96);
const spaces = [...' \t\r\n\v\f\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
const odd = ['', '  \t', '\r\n', '\u0085', '\u200b', '\u180e', '\u0000', '한', '😄', ...spaces];
const numbers = ['', '0', '00', '000000', '1', '2', '09', '000009', '999999', '0000001',
  '1000000', '18446744073709551616', '9'.repeat(400), '-1', '+1', '２', '١', '1.0', '1e2'];
const atoms = ['S3-2', '[S3-2]', '[S3-02,S1-5]', '[S0-2, S3-0, S1-1]', '[S1234567-4]',
  '[S1-1,]', '[S3-2](x)', '![', '(', ']', '[', '](', ')', '[x](url', '](foo)', tick,
  tick.repeat(2), tick.repeat(3), '~~~', '~~~~', '\n', '\r', '\r\n', '한글', '🙂', '👩‍💻', ' ', '\t',
  '    ', 'x', '0', '-', ',', 'S', 'https://a.test/', '\ufeff', '\u3000'];

function* answers() {
  yield* ['', '한글', '🙂', 'S3-2', 's3-2', ' S3-2 ', 'S3-2\n', '[S3-2]', '[S3-2, S1-5]',
    '🙂한[S03-02][S3-2,S000003-2,S4-5][S4-5]', '[]', 'S', '[S1-1, s2-2]', '[S1-1,,S2-2]',
    '[[S3-2]](url)', '![S3-2](https://example.test/[S4-5])', '[a [S1-1](a(b)[S2-2])',
    '[S1-2](bad\n[S3-4])', '![x](a\r[S2-1])', '[S2-3] (url)', 'https://a.test/[S1-2]',
    '[S2-4][S4-2]', '[[S3-2](broken [S1-1]', '[a](x)[b](y)', '[a\n[S1-1](x))',
    tick+'a\n~~~\n[S1-2]\n~~~\n😀'+tick+'[S1-1]', '[x]('+tick+'a)[S1-2]'+tick,
    tick+'[x]('+tick+'[S1-1])', '🇰🇷👨‍👧e\u0301\r\n[S1-2,\r\n S3-4]', 'S'+'9'.repeat(10000)+'-2'];
  for (const a of numbers) for (const b of numbers) {
    const key = 'S'+a+'-'+b;
    yield key;
    yield '['+key+']';
    yield '[S2-3, '+key+', S1-1]';
  }
  for (const a of odd) for (const b of odd) {
    yield a+'S000001-000002'+b;
    yield '한😀['+a+'S1-2'+b+','+a+'S3-4'+b+']';
    yield '[S'+a+'1-'+b+'3]';
  }
  for (const m of [tick, '~']) for (const close of [tick, '~']) {
    for (const indent of ['', ' ', '   ', '    ', '\t']) for (const n of [2,3,4,7]) {
      for (const k of [0,2,3,4,8]) for (const tail of ['', ' x', ' \ufeff', '\u200b']) {
        yield '😀[S1-1]\r\n'+indent+m.repeat(n)+'lang\n[S2-2]\n '+close.repeat(k)+tail+'\r\n[S3-3]';
      }
    }
  }
  for (let i = 1; i <= 8; i++) for (let j = 1; j <= 8; j++) {
    yield '말 '+tick.repeat(i)+' [S1-1] '+tick.repeat(j)+' [S2-2] '+tick.repeat(i)+' [S3-3]';
  }
  let seed = 0x83dad069;
  const next = n => ((seed = (Math.imul(1664525, seed) + 1013904223) >>> 0) % n);
  for (let i = 0; i < 6000; i++) {
    let text = '';
    for (let k = 1+next(50); k > 0; k--) text += atoms[next(atoms.length)];
    yield text;
  }
  yield '한글😄'.repeat(50000)+'[S999999-1]';
  yield '['+Array.from({length: 2048}, (_, i) => 'S'+(i+1)+'-2').join(', ')+']';
  yield ('한 '+tick+'[S4-1]'+tick+' ![S3-2](👻) [S3-2,S2-1]\r\n').repeat(512);
}

export function* cases() {
  const mix = ('한🙂 [S3-2,S1-5] '+tick+'[S4-4]'+tick+' ![S5-5](a)\r\n~~~\n[S1-1]\n~~~\n').repeat(40);
  yield ['key', '\ufeff S123456-000003\n', 123456, 3];
  yield ['text', mix, 999999, 999999];
  const values = [0, 1, 2, 999999, 1000000, 12345678, -1, Number.MAX_SAFE_INTEGER];
  let i = 0;
  for (const text of answers()) {
    yield ['-', text, values[i % values.length], values[Math.floor(i/values.length) % values.length]];
    i++;
  }
}
