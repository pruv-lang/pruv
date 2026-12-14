const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const m = require(process.argv[2]);

const root = path.resolve('home');
const file = path.join(root, 'sample');
const link = path.join(root, 'alias');
fs.mkdirSync(root);
fs.mkdirSync(path.join(root, 'dir'));
fs.writeFileSync(file, 'abcdef');
fs.symlinkSync(file, link, 'file');
const home = m.canonical(root);
assert.equal(home, fs.realpathSync.native(root));
assert.equal(m.canonical(link), m.canonical(file));
assert.equal(m.plainDir(root), true);
assert(Math.abs(m.modifiedMs(file) - fs.lstatSync(file).mtimeMs) < 0.001);
assert.equal(m.pathKind(path.join(root, 'absent')), -1);
for (const [name, kind] of [['sample', 1], ['dir', 2], ['alias', 3]]) {
  assert.equal(m.childKind(root, name), kind);
  assert.equal(m.pathKind(path.join(root, name)), kind);
}
assert.deepEqual(m.readIn(home, file, 2, 3), Buffer.from('cde'));
assert.equal(m.readIn(home, link, 0, 1), null);
assert.equal(m.readIn(home.slice(0, -1), file, 0, 1), null);
const projects = path.join(root, 'projects');
fs.mkdirSync(path.join(projects, 'project', 'chats'), { recursive: true });
fs.symlinkSync(path.join(projects, 'project'), path.join(projects, 'redirect'),
  process.platform === 'win32' ? 'junction' : 'dir');
assert.equal(m.hasChats(root, 'project'), true);
const suffixesForHost = process.platform === 'win32' ? ['', '/', '///', '\\', '\\/'] : ['', '/', '///'];
for (const suffix of suffixesForHost) {
  assert.equal(m.hasChats(root, 'redirect' + suffix), false);
  assert.equal(m.pathKind(path.join(projects, 'redirect') + suffix), 3);
  assert.equal(m.childKind(projects, 'redirect' + suffix), 3);
  assert.equal(m.hasChats(root, 'project' + suffix), true);
}
assert.equal(m.within(true, 'C:/HOME', 'c:\\home/x'), true);
assert.equal(m.within(true, 'C:/', 'c:\\dir'), true);
assert.equal(m.within(true, '//Server/share/', '\\\\server\\SHARE\\x'), true);
assert.equal(m.within(true, '//Server/share', '\\\\SERVER\\share2\\x'), false);
assert.equal(m.within(false, '/HOME', '/home/x'), false);
assert.equal(m.within(false, '/', '/home/x'), true);

assert.equal(m.within(false, '', '/file'), false);
assert.equal(m.within(true, '', '\\file'), false);
assert.equal(m.within(true, 'C:\\Users\\K', 'c:\\users\\k\\x'), false);
assert.equal(m.within(true, 'C:\\İ', 'C:\\i\u0307\\x'), false);
assert.equal(m.within(true, 'C:\\ς', 'c:/Σ/x'), true);
assert.equal(m.within(true, 'C:\\ß', 'c:/SS/x'), false);
assert.equal(m.within(true, 'C:\\ß', 'c:/ß/x'), true);

const roots = ['', '/', '//', '///', 'a/', '../', 'C:', 'd:/', 'D:\\dir\\', '\\', '\\\\',
  '//?/', '//./', '//server/share', '\\\\server\\share\\', '//server//share/', '\\\\?\\C:\\',
  '\\\\?\\UNC\\server\\share\\', '\\\\.\\pipe\\', '🌳/한글/', 'C:dir/', 'a/../../'];
const tails = ['', '.', '..', '/', '\\', 'b', '../x', './/a/..', 'x/../', 'a\\b//c',
  'COM1:', 'AUX:/b', 'CON:part', 'file.txt/', 'd:here', 'D:/sub', 'x:y', 'a/../../b', '한글🌳', 'a//b///', 'x\\..\\y\\'];
const devices = ['nul', 'con', 'aux', 'prn', 'com1', 'lpt3', 'CoM¹', 'LPT²', 'com9'];
const suffixes = ['', ' ', '.', 'a', '1', '/', '\\', ':', '//', '/x', 'ä', '😀'];
const inputs = [...new Set([
  ...roots.flatMap(r => tails.map(t => r + t)),
  ...devices.flatMap(d => suffixes.map(s => d + s)),
  ':', '::', ':/', './nul.', 'a/../nul.', 'COM0.', 'LPT10',
])];
assert(inputs.length >= 200);
for (const win of [false, true]) {
  const p = win ? path.win32 : path.posix;
  assert.equal(m.sep(win), p.sep);
  for (const a of inputs) {
    const label = JSON.stringify([win, a]);
    assert.equal(m.absolute(win, a), p.isAbsolute(a), label);
    assert.equal(m.parent(win, a), p.dirname(a), label);
    assert.equal(m.base(win, a), p.basename(a), label);
    for (const b of ['', 'child', '../p/', '/x', 'd:rel', 'E:/abs', '//a/b/c', '\\..\\']) {
      const pair = JSON.stringify([win, a, b]);
      assert.equal(m.joined(win, a, b), p.join(a, b), 'join ' + pair);
      assert.equal(m.resolved(win, a, b), p.resolve(a, b), 'resolve ' + pair);
    }
  }
}
console.log('Matched both path grammars on', inputs.length, 'distinct inputs');
