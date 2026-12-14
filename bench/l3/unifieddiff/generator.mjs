// Synthetic inputs only. Lines without a git header and hunk-only fragments
// exercise the older forms still accepted by the turn reader.
const header = p => 'diff --git a/' + p + ' b/' + p;
const pair = p => '--- a/' + p + '\n+++ b/' + p;
const edit = '@@ -1 +1 @@ title\n-old\n+new';
const kinds = ['modified', 'added', 'deleted', 'renamed'];
const rows = paths => paths.map((path, i) => ({
  path, kind: kinds[i % 4], added: i + 7, removed: i * 3 + 2
}));
const patch = (paths, patched, roots = []) => ({changes: rows(paths), patched, roots});

export function* cases() {
  const fixed = [
    '', '\n', '\n\n', 'index 123..456 100644', edit, edit + '\nrename to recovered',
    pair('legacy') + '\n' + edit,
    '--- /dev/null\n+++ b/new\n@@ -0,0 +1,2 @@\n+one\n+two',
    '--- a/gone\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b',
    '--- /dev/null\n+++ /dev/null',
    '--- a/x\t1970\n+++ b/y\t2026\n' + edit,
    '--- /absolute/x\n+++ /absolute/x\n' + edit,
    header('new') + '\nnew file mode 100644\n--- /dev/null\n+++ b/new',
    header('gone') + '\ndeleted file mode 100755\n--- a/gone\n+++ /dev/null',
    header('x') + '\nold mode 100644\nnew mode 100755',
    header('bin') + '\nBinary files a/bin and b/bin differ',
    header('img') + '\nnew file mode 100644\nGIT binary patch\nliteral 3\nABCD',
    'diff --git a/src b/dst\nsimilarity index 100%\ncopy from src\ncopy to dst',
    'diff --git a/src b/dst\nrename from src\nrename to dst\n' + pair('src') + '\n' + edit,
    'diff --git a/src b/dst\nrename from src\nrename to dst\n' + pair('other') + '\n' + edit,
    'diff --git a/src b/dst\nrename from src\nrename to dst\n--- a/src\n+++ b/dst\n' + edit,
    'diff --git "a/한 글" "b/한 글"\n--- "a/한 글"\n+++ "b/한 글"\n' + edit,
    'diff --git "a/\\355\\225\\234" "b/\\355\\225\\234"\n' + edit,
    header('space here') + '\nrename from old name\nrename to  새 이름😀 ',
    header('x') + '\n@@ -2,1 +2,1 @@\n--- a/inside\n+++ b/inside\n' + pair('real'),
    header('x') + '\n@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file',
    header('x') + '\n@@ -1,0 +1,0 @@\n' + pair('y'),
    header('x') + '\n@@ -1,2 +2,1 @@\n context\n-lost\n' + pair('y'),
    header('x') + '\n@@ -1,1 +1,2 @@\n\n+line\n' + pair('y'),
    header('x') + '\n@@ -0001,000 +0,0001 @@\n+ok\n' + pair('y'),
    header('x') + '\n@@ -0,0 +1,' + '9'.repeat(512) + ' @@\n+x\n' + pair('y'),
    header('x') + '\r\n' + pair('x').replaceAll('\n','\r\n') + '\r\n' + edit.replaceAll('\n','\r\n'),
    '--- a/path\tdata\u2028tail\tstamp\n+++ b/path\tdata\u2028tail\tstamp',
    '--- a/empty\n+++ b/\n' + edit,
    [header('a'), edit, header('b'), 'new file mode', header('a'), 'deleted file mode',
      header('b'), edit, header('a'), edit, header('c'), edit].join('\n')
  ];
  for (const space of '\t\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff\u0085\u180e\u200b') {
    fixed.push(header('a'+space+'b')+'\n--- '+space+'a/old'+space+'\n+++ '+space+'b/한'+space);
  }
  for (const diff of fixed) {
    for (const limit of [undefined, 0, 1, 2, 3, -1, -2, -1073741824, 1073741824]) yield {diff, limit};
  }
  let seed = 0x83dad06;
  const pick = a => a[(seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) % a.length];
  const names = ['a', 'b', 'd/a', 'x\\a', '한글', '😀', 'a b', '/dev/null', '', '한/😀', 'x\0y', 'a/', 'e\u0301'];
  const fragments = [...fixed, '--- ', '+++ ', 'rename from ', 'rename to ', 'new file mode',
    'deleted file mode', '@@ -0, +1 @@', '@@ - +2 @@', '@@ -2 +1, @@', '@@ -1 +2 @',
    '@@ -1 +2,3 @@', '@@ -1,2 +1,0 @@', '--- a/x', '+++ b/x', '-foo', '+bar', ' ', '\\'];
  for (let i = 0; i < 3000; ++i) {
    const lines = [header(pick(names))];
    for (let j = 0; j < i % 14; ++j) lines.push(pick(fragments));
    yield {diff: lines.join(pick(['\n','\n','\r\n'])), limit: pick([0,1,2,3,100,-1,-3])};
  }
  yield patch([], []);
  yield patch(names, []);
  yield patch(['a', 'd/a', 'a', 'd\\a'], ['/x/d/a', '/x/d/a', '/y/a', '/z/d/a', '/w/a'], ['/z','/w']);
  yield patch(['a','a'], ['/x/a','/x/a']);
  yield patch(['file','file','file','file'], ['C:\\한\\file','C:/한/file','/d/file'], ['C:/한','/d']);
  yield patch(['한/😀','😀','한/😀'], ['/a/한/😀','/b/한/😀','/😀'], ['/b','']);
  yield patch(['','a','/a','a/'], ['/','/a','//a','/a/'], ['']);
  yield patch(['a'], ['a','/ba','x/a','z/a']);
  for (let i = 0; i < 1200; ++i) {
    const paths = Array.from({length: i % 22 + 1}, () => pick(names));
    const roots = ['', '/work', 'C:\\한', '/tmp/sub', '😀'];
    const patched = paths.map(p => pick(roots) + pick(['/','\\']) + p);
    yield patch(paths, [...patched, ...patched.slice(0, 3)], [pick(roots), pick(roots)]);
  }
  const many = Array.from({length: 12000}, (_, i) => [header('src/'+i),pair('src/'+i),edit].join('\n')).join('\n');
  for (const limit of [undefined, 0, 11999, 12000, -1]) yield {diff: many, limit, smoke: limit === undefined ? 'files' : '-'};
  yield {diff: header('huge')+'\n@@ -1,50000 +1,50000 @@\n'+('-'+'한'.repeat(16)+'\n+'+'z'.repeat(48)+'\n').repeat(50000)+pair('tail'), smoke:'hunk'};
  yield {diff: pair('long')+'\n@@ -0,0 +1 @@\n+'+'😀'.repeat(524288)};
  const long = '한'.repeat(65536);
  yield {diff: pair(long)};
  yield patch([long], ['/x/'+long, '/root/'+long], ['/root']);
  const paths = Array.from({length: 500}, (_, i) => 'src/'+i+'.ts');
  yield {...patch(paths, paths.map(p => '/repo/'+p), ['/repo']), smoke:'patch'};
}
