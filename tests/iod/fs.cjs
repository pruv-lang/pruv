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
// realpath_spelled against the JavaScript fs.realpathSync: links are replaced, the rest is
// spelled as given (other letters only where the file system folds case).
for (const name of [root, link, file, `${root}/dir/../sample`, root.toUpperCase(), `${root}/SAMPLE`, `${root}/absent`]) {
  let expected = '';
  try { expected = fs.realpathSync(name); } catch {}
  assert.equal(m.spelled(name), expected, name);
}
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
// open_read_follow against fs.openSync(path, 'r'): the same bytes, or a failure of
// the same class (1 for ENOENT, 2 otherwise).
const follow = path.join(root, 'follow');
fs.mkdirSync(follow);
const at = name => path.join(follow, name);
fs.symlinkSync(link, at('chain'), 'file');
fs.symlinkSync('absent', at('dangling'), 'file');
fs.symlinkSync('loop', at('loop'), 'file');
fs.symlinkSync(path.join(root, 'dir'), at('folder'), 'dir');
fs.symlinkSync(path.join(root, 'dir'), at('junction'), 'junction');
fs.writeFileSync(path.join(root, 'dir', 'inner'), 'inner');
const nodeRead = target => {
  let fd;
  try { fd = fs.openSync(target, 'r'); } catch (e) { return [e.code === 'ENOENT' ? 1 : 2, null]; }
  try {
    const bytes = Buffer.alloc(16);
    return [0, bytes.subarray(0, fs.readSync(fd, bytes, 0, bytes.length, 0))];
  } catch {
    return [0, null];
  } finally {
    fs.closeSync(fd);
  }
};
for (const target of [file, link, at('chain'), at('dangling'), at('loop'), at('folder'), at('junction'),
  path.join(at('folder'), 'inner'), path.join(at('junction'), 'inner'), at('missing'), path.join(file, 'child'),
  file + path.sep, link + path.sep, at('folder') + path.sep, '']) {
  assert.deepEqual([m.followError(target), m.readFollow(target, 16)], nodeRead(target), JSON.stringify(target));
}
const exe = path.join(root, 'probe.exe');
assert.equal(m.installCandidate(root, false), false);
assert.equal(m.installCandidate(exe, true), false);
fs.writeFileSync(exe, 'M', {mode: 0o700});
assert.equal(m.installCandidate(exe, true), false);
fs.writeFileSync(exe, '#!');
assert.equal(m.installCandidate(exe, true), false);
fs.writeFileSync(exe, 'MZpayload');
for (const mode of [0o600, 0o700]) {
  fs.chmodSync(exe, mode);
  let executable = true;
  try { fs.accessSync(exe, fs.constants.X_OK); } catch { executable = false; }
  assert.equal(m.installCandidate(exe, true), executable);
  assert.equal(m.installCandidate(exe, false), executable);
}
fs.unlinkSync(exe);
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
// The form every Windows file call takes. The drive paths sit on both sides of the
// shortcut that skips the resolver.
const drives = ['C:', 'C:a', 'C:\\', 'c:\\a', 'C:\\a\\b.txt', 'C:\\a\\', 'C:\\\\a', 'C:\\a\\\\b', 'C:\\.', 'C:\\..',
  'C:\\a\\.', 'C:\\a\\..', 'C:\\a\\.\\b', 'C:\\a\\..\\b', 'C:\\...', 'C:\\.a\\..b', 'C:\\a. \\b.', 'C:\\a ',
  'C:\\a/b', 'C:/a', 'C:\\x:y', 'C:\\CON', 'C:\\한글\\🌳', 'CC:\\a', '1:\\a', 'é:\\a', '[:\\a', 'C:\\..\\b', 'C:\\.\\b'];
for (const a of [...drives, ...inputs, ...inputs.map(a => 'C:\\' + a), ...inputs.map(a => '\\\\server\\share\\' + a)]) {
  assert.equal(m.verbatim(a), path.win32.toNamespacedPath(a), 'namespaced ' + JSON.stringify(a));
}
// Unlike Node, a path with a NUL keeps the caller's text for the OS call to refuse.
assert.equal(m.verbatim('C:\\a\0b'), 'C:\\a\0b');
console.log('Matched both path grammars on', inputs.length, 'distinct inputs');

// Checks the copy and remove outcomes of a session folder.
// The host encodes the folder before the call.
const source = path.resolve('source');
const dest = path.resolve('dest');
const folder = encodeURIComponent('/project/한글');
const thread = 'example-1';
const parentOf = home => path.join(home, 'sessions', folder);
const session = home => path.join(parentOf(home), thread);
const from = session(source);
const target = session(dest);
fs.mkdirSync(from, {recursive: true});
const payload = Buffer.alloc(200003, 0xe7);
fs.writeFileSync(path.join(from, 'chat_history.jsonl'), payload);
fs.writeFileSync(path.join(from, 'summary.json'), '{}');
fs.writeFileSync(path.join(from, 'auth.json'), 'excluded');
fs.writeFileSync(path.join(from, 'session.lock'), '');
fs.mkdirSync(path.join(from, 'usage.json'));
fs.symlinkSync(path.join(from, 'summary.json'), path.join(from, 'events.jsonl'), 'file');
const copy = (verified, abort = -1, id = thread) => m.copySessionFolder(source, dest, folder, id, verified, abort);
const remove = home => m.removeSessionCopy(home, source, folder, thread);
const dirLink = (dir, name) => fs.symlinkSync(dir, name, process.platform === 'win32' ? 'junction' : 'dir');
assert.equal(copy(true, -1, '../other'), -1);
assert.equal(copy(true, -1, 'missing'), -1);
assert.equal(copy(true, 0), -5);
assert.deepEqual(fs.readdirSync(parentOf(dest)), []);
assert.equal(copy(false), -6);
assert.deepEqual(fs.readdirSync(parentOf(dest)), []);
assert.equal(copy(true), 4);
assert.deepEqual(fs.readdirSync(parentOf(dest)), [thread]);
assert.deepEqual(fs.readdirSync(target).sort(), ['chat_history.jsonl', 'summary.json']);
assert.deepEqual(fs.readFileSync(path.join(target, 'chat_history.jsonl')), payload);
fs.writeFileSync(path.join(target, 'summary.json'), 'preserve');
assert.equal(copy(true), -4);
assert.equal(fs.readFileSync(path.join(target, 'summary.json'), 'utf8'), 'preserve');
assert.equal(remove(dest), true);
assert.equal(remove(dest), true);
assert.equal(remove(source), false);
dirLink(from, target);
assert.equal(remove(dest), false);
assert.equal(copy(true), -4);
assert.equal(fs.lstatSync(target).isSymbolicLink(), true);
const redirected = path.resolve('redirected');
fs.mkdirSync(path.join(redirected, 'sessions'), {recursive: true});
dirLink(parentOf(source), parentOf(redirected));
assert.equal(remove(redirected), false);
const nested = path.join(source, 'nested');
fs.mkdirSync(session(nested), {recursive: true});
assert.equal(remove(nested), false);
assert.equal(fs.existsSync(session(nested)), true);
assert.deepEqual(fs.readFileSync(path.join(from, 'chat_history.jsonl')), payload);
dirLink(from, path.join(parentOf(source), 'linked'));
assert.equal(copy(true, -1, 'linked'), -1);
const orphan = path.resolve('orphan');
fs.mkdirSync(session(orphan), {recursive: true});
assert.equal(m.removeSessionCopy(orphan, path.resolve('absent-home'), folder, thread), true);
assert.equal(fs.existsSync(session(orphan)), false);
// Additional guards beyond the reference fixture.
fs.mkdirSync(path.join(parentOf(source), 'empty'));
assert.equal(copy(true, 0, 'empty'), -5);
assert.deepEqual(fs.readdirSync(parentOf(dest)), [thread]);
const overlap = path.resolve('overlap');
const inside = path.join(session(overlap), 'original');
fs.mkdirSync(inside, {recursive: true});
for (const original of [session(overlap), inside]) {
  assert.equal(m.removeSessionCopy(overlap, original, folder, thread), false);
  assert.equal(fs.existsSync(inside), true);
}
// One large file: check 1 is the entry scan, later checks precede each read.
// Two passing checks cancel after the first chunk, inside the stream copy.
const big = path.join(parentOf(source), 'big');
fs.mkdirSync(big);
fs.writeFileSync(path.join(big, 'chat_history.jsonl'), payload);
for (const abort of [1, 2]) {
  assert.equal(copy(true, abort, 'big'), -5);
  assert.deepEqual(fs.readdirSync(parentOf(dest)), [thread]);
}
assert.equal(copy(true, 100, 'big'), 0);
assert.deepEqual(fs.readFileSync(path.join(parentOf(dest), 'big', 'chat_history.jsonl')), payload);
// Linux accepts names that are not UTF-8. Node and the adapter decode them
// lossily, so the allow-list skips them. APFS refuses such names and Windows
// already stores the replacement character, which is skipped the same way.
const odd = path.join(parentOf(source), 'odd');
fs.mkdirSync(odd);
fs.writeFileSync(path.join(odd, 'summary.json'), '{}');
let invalid = 0;
try {
  fs.writeFileSync(Buffer.concat([Buffer.from(odd + path.sep), Buffer.from([0x62, 0xff])]), '');
  invalid = 1;
} catch (error) {
  assert.notEqual(process.platform, 'linux', String(error));
}
assert.equal(copy(true, -1, 'odd'), invalid);
assert.deepEqual(fs.readdirSync(path.join(parentOf(dest), 'odd')), ['summary.json']);
console.log('Session copy, cancellation, collision and rollback checks passed');

// The probe binary wrote the text pruv_text gives for each bit pattern.
const numbers = fs.readFileSync('numbers.txt', 'utf8').trimEnd().split('\n');
assert.equal(numbers.length, 40000);
for (const line of numbers) {
  const [bits, text] = line.split(' ');
  assert.equal(text, String(Buffer.from(bits, 'hex').readDoubleBE()), bits);
}
console.log('Number text matches String(x)');
