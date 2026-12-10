"""LMAP-BQ runner: generated cases (boundaries + random) judged by Node on the Lair source at 62c32494, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand,
hand and Pruv alternating inside every round.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '62c32494'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=15)
ap.add_argument('--cells', default='compare:1,compare:10000,title:4096,title:1048576',
                help='perf cells: compare:<pairs> (M 1, L 10,000), title:<bytes> (M 4 KB, L 1 MB)')
ap.add_argument('--lair-copy', help='a folder holding the two source files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/enginever.rs'

# The exact source lines judged, each asserted once against its file at LAIR_COMMIT. engine-latest.ts: parseSemver
# 43-46, compareVersions 48-68, ChannelRead / readChannelFile 70-83, claudeConfigDir 85-89, the managed path of
# claudeChannel 93-95 (wrapped in `managedOf`, the rest of claudeChannel reads files), pick 133-137. markdown-file.ts:
# TITLE_MAX 8, titleOf 21-34. Not ported: fetchEngineLatest, planFor, body, json, httpError, the caches,
# readMarkdownFile and the file reads of readChannelFile / claudeChannel (host IO, README).
SRC_LATEST = 'src/backend/engine-latest.ts'
SRC_MD = 'src/backend/migrate/markdown-file.ts'
PIECES = [(SRC_LATEST, r'''function parseSemver(text: string | undefined): SemVer | undefined {
  const match = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec((text ?? '').trim());
  return match ? { core: [Number(match[1]), Number(match[2]), Number(match[3])], pre: match[4] ? match[4].split('.') : [] } : undefined;
}'''), (SRC_LATEST, r'''/** semver 비교. 꼬리표가 붙은 판은 같은 숫자의 정식판보다 낮다. 읽지 못하면 undefined. */
export function compareVersions(a: string | undefined, b: string | undefined): number | undefined {
  const left = parseSemver(a);
  const right = parseSemver(b);
  if (!left || !right) return undefined;
  for (let i = 0; i < 3; i++) if (left.core[i] !== right.core[i]) return left.core[i] < right.core[i] ? -1 : 1;
  if (!left.pre.length || !right.pre.length) return left.pre.length === right.pre.length ? 0 : left.pre.length ? -1 : 1;
  for (let i = 0; i < Math.max(left.pre.length, right.pre.length); i++) {
    const x = left.pre[i];
    const y = right.pre[i];
    if (x === undefined) return -1;
    if (y === undefined) return 1;
    if (x === y) continue;
    const xn = /^\d+$/.test(x);
    const yn = /^\d+$/.test(y);
    if (xn && yn) return Number(x) < Number(y) ? -1 : 1;
    if (xn !== yn) return xn ? -1 : 1;
    return x < y ? -1 : 1;
  }
  return 0;
}'''), (SRC_LATEST, r'''type ChannelRead = { channel: string } | { unknown: true };

function readChannelFile(path: string): ChannelRead | 'none' {
  let text: string;
  try { text = readFileSync(path, 'utf8'); }
  catch (error) { return (error as NodeJS.ErrnoException).code === 'ENOENT' ? 'none' : { unknown: true }; }
  try {
    const parsed = JSON.parse(text) as unknown;
    if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) return { unknown: true };
    const value = (parsed as Record<string, unknown>).autoUpdatesChannel;
    if (value === undefined) return 'none';
    return value === 'latest' || value === 'stable' ? { channel: value } : { unknown: true };
  } catch { return { unknown: true }; }
}'''), (SRC_LATEST, r'''/** Claude 설정 폴더. `claude update` 는 앱 환경의 CLAUDE_CONFIG_DIR 을 따르므로 조회도 같은 폴더를 읽는다. */
export function claudeConfigDir(home: string = homedir(), env: NodeJS.ProcessEnv = process.env): string {
  const dir = env.CLAUDE_CONFIG_DIR?.trim();
  return dir ? dir : join(home, '.claude');
}'''), (SRC_LATEST, r'''  const managed = platform === 'win32' ? 'C:\\Program Files\\ClaudeCode\\managed-settings.json'
    : platform === 'darwin' ? '/Library/Application Support/ClaudeCode/managed-settings.json'
      : '/etc/claude-code/managed-settings.json';'''), (SRC_LATEST, r'''function pick(value: unknown): string {
  const text = typeof value === 'string' ? value.trim() : '';
  if (!parseSemver(text)) throw new WireError(wire('wireEngine.latest.invalidFormat'));
  return text.replace(/^v/, '');
}'''), (SRC_MD, r'''const TITLE_MAX = 300;'''), (SRC_MD, r'''function titleOf(text: string, name: string): string {
  for (const raw of text.split('\n')) {
    const line = raw.replace(/\r$/, '');
    if (line.trim() === '') continue;
    if (line.startsWith('# ')) {
      const title = line.slice(2).trim();
      if (title) return title.slice(0, TITLE_MAX);
    }
    break;
  }
  const base = name.split(/[\\/]/).pop() ?? name;
  const dot = base.lastIndexOf('.');
  return (dot > 0 ? base.slice(0, dot) : base).slice(0, TITLE_MAX);
}''')]
MANAGED = 4  # the piece wrapped as `export function managedOf(platform) { <piece> return managed; }`
# what the module imports, given here: fs, a Node v26.4.0 `join` of the judged platform (posix or win32), stubs for
# homedir / wire / WireError, the KD-4 cut (used from kd4.ts on)
PRELUDE = r'''import { readFileSync } from 'node:fs';
import nodePath from 'node:path';
let PLATFORM = 'linux';
export const setPlatform = p => { PLATFORM = p; };
const join = (...parts) => (PLATFORM === 'win32' ? nodePath.win32 : nodePath.posix).join(...parts);
const homedir = () => '/home/unset';
export class WireError extends Error {}
const wire = key => key;
const kdCut = t => { let n = Math.min(t.length, TITLE_MAX); if (n < t.length && n > 0 && t.charCodeAt(n - 1) >= 0xd800 && t.charCodeAt(n - 1) <= 0xdbff) n--; return t.slice(0, n); };
'''
EXPORTS = 'export { parseSemver, readChannelFile, pick, titleOf };'
# kd4.ts: README KD-4, the 300-unit title cut backs off one unit rather than end on a lone high surrogate. kd1.ts: kd4.ts
# and KD-1, `trim()` of ASCII white space only. kd2.ts: kd1.ts and KD-2, core numbers of 1 to 15 digits (longer ones
# are not exact as JS numbers). spec.ts: kd2.ts and KD-3, numeric prerelease ids compared by exact value.
WS = r'[\t\n\v\f\r ]'
KD4_EDITS = [('title.slice(0, TITLE_MAX)', 'kdCut(title)', 1),
             ('(dot > 0 ? base.slice(0, dot) : base).slice(0, TITLE_MAX)', 'kdCut(dot > 0 ? base.slice(0, dot) : base)', 1)]
KD1_EDITS = [('.trim()', rf".replace(/^{WS}+|{WS}+$/g, '')", 5)]
KD2_EDITS = [(r'(\d+)', r'(\d{1,15})', 3)]
KD3_EDITS = [('Number(x) < Number(y)', 'BigInt(x) < BigInt(y)', 1)]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT + EXPORTS), kd4.ts, kd1.ts, kd2.ts, spec.ts"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    files = {p: source_text(p).split('\n') for p in (SRC_LATEST, SRC_MD)}
    for path, w in PIECES:
        lines, n = files[path], w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    body = [w if i != MANAGED else f'export function managedOf(platform) {{\n{w}\n  return managed;\n}}'
            for i, (_, w) in enumerate(PIECES)]
    s = '\n\n'.join(body) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(PRELUDE + '\n' + s)
    for name, edits in (('kd4.ts', KD4_EDITS), ('kd1.ts', KD1_EDITS), ('kd2.ts', KD2_EDITS), ('spec.ts', KD3_EDITS)):
        for old, new, k in edits:
            assert s.count(old) == k, (name, old, s.count(old))
            s = s.replace(old, new)
        (dst / name).write_text(PRELUDE + '\n' + s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(s):
    return recipe([(s, 1)])


def case(p, *a, **extra):
    return {'p': p, 'args': [x if isinstance(x, str) and len(x) <= 1 and x in '0123' else x for x in a], **extra}


def t(s):
    return one(s)


def f(x):
    return '1' if x else '0'


# versions: the grammar's edges (v, three cores, leading zeros, 15 / 16 / 20 digit cores, prerelease / build forms,
# empty ids, bad chars), the KD-1 spaces (ASCII and U+00A0 / U+FEFF / U+2028 / U+3000), non-ASCII digits
D15, D16 = '9' * 15, '9' * 16
VERSIONS = ['', '1', '1.2', '1.2.3', 'v1.2.3', 'V1.2.3', 'vv1.2.3', '1.2.3.4', '01.02.03', '0.0.0', '1.2.3-', '1.2.3-a',
            '1.2.3-a.b', '1.2.3-a..b', '1.2.3-.a', '1.2.3-a.', '1.2.3-0', '1.2.3-01', '1.2.3-1', '1.2.3-a-b',
            '1.2.3-a_b', '1.2.3+', '1.2.3+b', '1.2.3+b.1', '1.2.3-rc.1+b', '1.2.3+b-rc', '1.2.3-rc+b+c', '1.2.3 ',
            ' 1.2.3', '\t1.2.3\n', '\v\f1.2.3\r', '\u00a01.2.3', '1.2.3\u00a0', '\ufeff1.2.3', '1.2.3\u2028', '\u30001.2.3',
            '1.2.3\x1c', ' v1.2.3 ', 'v 1.2.3', '1 .2.3', '١.2.3', '1.2.3-é', f'{D15}.0.0', f'{D16}.0.0',
            f'1.{D15}.{D15}', f'1.2.{D16}', '12345678901234567890.0.0', '9007199254740993.0.0', '9007199254740992.0.0',
            '1.2.3-12345678901234567890', '1.2.3-12345678901234567891', '1.2.3-9007199254740993', '1.2.3-9007199254740992',
            '1.2.3-rc.1', '1.2.3-rc.2', '1.2.3-rc.10', '1.2.3-rc.01', '1.2.3-RC.1', '1.2.3-alpha', '1.2.3-alpha.1',
            '1.2.3-alpha.beta', '1.2.3-beta', '1.2.3-beta.2', '1.2.3-beta.11', '1.2.3-rc.1.0', '1.2.3-1.a', '1.2.3-a.1',
            '1.2.4', '1.3.0', '2.0.0', '0.9.9', '1.2.2', '1.2.3-z', '1.2.3-Z', '1.2.3--', '1.2.3-0a', '1.2.3-a0',
            '1.2.3-00', '1.2.3-000', '1.2.3-0.0', '-1.2.3', '+1.2.3', 'x1.2.3', '1.2.3x']
CHANNEL_JSON = ['{}', '{"autoUpdatesChannel":"latest"}', '{"autoUpdatesChannel":"stable"}', '{"autoUpdatesChannel":"Latest"}',
                '{"autoUpdatesChannel":" latest"}', '{"autoUpdatesChannel":"latest "}', '{"autoUpdatesChannel":""}',
                '{"autoUpdatesChannel":null}', '{"autoUpdatesChannel":1}', '{"autoUpdatesChannel":true}',
                '{"autoUpdatesChannel":[]}', '{"autoUpdatesChannel":{}}', '{"autoUpdatesChannel":["latest"]}',
                '{"autoUpdatesChannel":"latest\\u0000"}', '{"autoUpdatesChannel":"stablE"}', '{"autoUpdatesChannel":"beta"}',
                '{"autoUpdatesChannel":"lateste"}', '{"autoUpdatesChannel":"lates"}', '{"autoupdateschannel":"latest"}',
                '{"other":"latest"}', '{"autoUpdatesChannel":"stable","autoUpdatesChannel":"latest"}',
                '{"autoUpdatesChannel":"\\u0073table"}', '{"autoUpdatesChannel":"\uc548\ub155"}', '{"x":1,"autoUpdatesChannel":"stable"}']
# homes: posix forms ('.', '..', runs of '/', trailing '/', relative, empty) and win32 forms in the ported range
# (README: no `:` but a drive `X:` at the start, not a UNC start of exactly two separators then a name)
HOMES = ['', '/', '//', '///', '/home/me', '/home/me/', '/home/me//', 'home/me', '.', '..', './a', '../a', 'a/..', 'a/../..',
         '/a/../..', '/a/./b/../c', '/..', '/../a', 'a/./', '...', 'a/.../b', '.a', 'a/.b/..', '/Users/Me',
         'C:', 'C:\\', 'C:/', 'c:\\Users\\Me', 'C:\\Users\\Me\\', 'C:Users', 'C:..', 'C:\\..\\..', 'C:\\a\\..\\b',
         '\\', '\\\\\\', '\\\\\\a', '/\\/a', '\\a\\b', 'a\\b', 'a\\..\\..', '\\Users\\Me', '\\\\\\server\\share', 'é/홈',
         'Z:/x/./y', '1:\\a', ' /a ', 'a b/c', '/a//b//', '\\a\\\\b\\\\', '..\\..', '.\\.', 'a\\.\\b']
DIRS = [None, '', ' ', '\t\n', '/x', ' /x ', '\u00a0/x', '/x\u00a0', '\ufeff', '\u3000', '\u2028/x', '\r\n/x\r\n', 'C:\\cfg ', '.']
TITLE_TEXTS = ['', '\n', '# x', '#  x', '# ', '#', '#x', '## x', ' # x', '# x\r', '# x\r\n', '# x\r\r\n', '\n\n# x',
               '  \t\n# x', '\u00a0\n# x', '\ufeff# x', 'text\n# x', '# \u00a0', '#  \t ', '# \u00a0x\u00a0', '# x \u2028',
               '\r\n# x', '\r', '\r\r\n# y', '# a\n# b', '# \n# b', '#\t x', '# 한글 제목', '# 😀', '\u3000\n# z']
TITLE_NAMES = ['', 'a', 'a.md', '.md', '..md', 'a.b.md', 'a.', 'dir/a.md', 'dir\\a.md', 'dir/.md', 'dir.x/a', 'dir.x/a.md',
               'a/', 'a\\', '/', 'x/y\\z.txt', 'é.md', '한글.md', '😀.md', 'a..', '.', '..']


def long_title(units, tail):
    """a heading of about `units` UTF-16 units: ASCII / Hangul / emoji pieces around the 300-unit cut"""
    return '# ' + 'a' * units + tail


def pins():
    out = []
    for v in VERSIONS:
        out.append(case('P', '1', t(v)))
        out.append(case('K', '1', t(v)))
    out.append(case('P', '0', '-'))
    out.append(case('K', '0', '-', v=42))
    out.append(case('K', '0', '-', v=None))
    out.append(case('K', '0', t('1.2.3'), v={'x': '1.2.3'}))
    for a in VERSIONS:
        for b in VERSIONS[::3] if len(a) % 2 else VERSIONS[1::3]:
            out.append(case('V', '1', t(a), '1', t(b)))
    # KD-3: numeric prerelease ids past 2^53 that the JS numbers make equal (both orders)
    for a, b in (('9007199254740992', '9007199254740993'), ('12345678901234567890', '12345678901234567891'),
                 ('99999999999999999', '100000000000000000'), ('1', '9007199254740993')):
        for x, y in ((a, b), (b, a)):
            out.append(case('V', '1', t('1.2.3-' + x), '1', t('1.2.3-' + y)))
            out.append(case('V', '1', t('1.2.3-rc.' + x), '1', t('1.2.3-rc.' + y)))
    for v in ('', '1.2.3', 'x'):
        out.append(case('V', '0', t(v), '1', t('1.2.3')))
        out.append(case('V', '1', t('1.2.3'), '0', t(v)))
        out.append(case('V', '0', t(v), '0', t(v)))
    for j in CHANNEL_JSON:
        o = json.loads(j)
        has = 'autoUpdatesChannel' in o
        val = o.get('autoUpdatesChannel')
        out.append(case('H', f(has), t(val if isinstance(val, str) else ''), j=j))
    for plat in range(4):
        out.append(case('M', str(plat)))
        for h in HOMES:
            if plat == 1 and not win_ported(h):
                continue
            for d in DIRS:
                out.append(case('D', f(d is not None), t(d or ''), t(h), str(plat)))
    for a in TITLE_TEXTS:
        for n in TITLE_NAMES:
            out.append(case('T', t(a), t(n)))
    # the 300-unit cut: ASCII, Hangul (3 bytes, 1 unit), emoji (4 bytes, 2 units) right at 298 / 299 / 300 / 301
    for k in (0, 1, 150, 297, 298, 299, 300, 301, 302, 600):
        for tail in ('', 'b', '가', '😀', '😀😀', '가😀', ' ', '😀 '):
            out.append(case('T', t(long_title(k, tail)), t('a.md')))
            out.append(case('T', t('\n'), t('dir/' + 'a' * k + tail + '.md')))
    out.append(case('T', recipe([('# ', 1), ('😀', 400)]), t('n')))
    out.append(case('T', recipe([('# ', 1), ('가', 400)]), t('n')))
    out.append(case('T', t('x'), recipe([('😀', 400), ('.md', 1)])))
    return out


def win_ported(home):
    """the win32 homes README ports: no `:` but a drive `X:` at the start, not exactly two separators then a name"""
    if ':' in (home[2:] if re.match(r'^[A-Za-z]:', home) else home):
        return False
    return not re.match(r'^[\\/]{2}[^\\/]', home)


R_VER = ['1', '0', '2', '10', '01', '.', '.', '.', '-', '+', 'v', 'a', 'rc', 'Z', '9' * 15, '9' * 16, ' ', '\u00a0', 'é', '-']
R_PATH = ['/', '\\', 'a', 'é', '.', '..', ' ', 'C:', 'Users', '\\\\']


def r_mix(r, pool, k):
    return ''.join(r.choice(pool) for _ in range(r.randint(0, k)))


def r_version(r):
    if r.random() < 0.6:
        core = '.'.join(r.choice(['0', '1', '2', '10', '01', '9' * r.randint(14, 17)]) for _ in range(3))
        pre = '' if r.random() < 0.3 else '-' + '.'.join(r_mix(r, ['0', '1', '2', '01', 'a', 'b', 'rc', '-', '10'], 3)
                                                         for _ in range(r.randint(1, 4)))
        build = '' if r.random() < 0.7 else '+' + r_mix(r, ['b', '1', '.', '-'], 4)
        lead = r.choice(['', '', 'v', ' ', '\t', '\u00a0'])
        return lead + core + pre + build + r.choice(['', '', ' ', '\n', '\u3000'])
    return r_mix(r, R_VER, 10)


def gen_cases():
    r = random.Random(args.seed)
    cases = pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.45:
            cases.append(case('V', f(r.random() < 0.97), t(r_version(r)), f(r.random() < 0.97), t(r_version(r))))
        elif k < 0.6:
            cases.append(case('P', '1', t(r_version(r))))
        elif k < 0.7:
            cases.append(case('K', '1', t(r_version(r))))
        elif k < 0.85:
            plat = r.randint(0, 3)
            h = r_mix(r, R_PATH, 8)
            if plat == 1 and not win_ported(h):
                continue
            d = r.choice(DIRS + [r_mix(r, [' ', '\t', '/x', '\u00a0'], 3)])
            cases.append(case('D', f(d is not None), t(d or ''), t(h), str(plat)))
        else:
            lines = [r.choice(['', ' ', '\t', '\r', '# ', '#', '# x', '# 가', '# 😀', 'text', '\u00a0', '# ' + 'a' * r.randint(290, 310)])
                     + r.choice(['', '😀', '가', ' ', '\r']) for _ in range(r.randint(0, 5))]
            cases.append(case('T', t('\n'.join(lines)), t(r_mix(r, ['a', '.', '/', '\\', 'md', '😀', '가'], 6))))
    return cases


def harness_line(cs):
    return ' '.join([cs['p'], *cs['args']])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'enginever', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@BY@', 'impl By for sol::pruv_owned::PruvText { fn by(&self) -> &[u8] { self.as_slice() } }' if backend == 'llvm' else '').replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


KD_COLS = ['KD-4', 'KD-1', 'KD-2', 'KD-3']


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        cols = e.split('\t')
        for i, name in enumerate(KD_COLS):
            if cols[i] != cols[i + 1]:
                kd.append(f"{name}:{cs['p']}")
        want = cols[-1]
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'TS != spec cells judged by the KD rows: {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('space_no_tab', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 10 && b <= 13);'),
    ('ident_no_dash', 'b == 46 || b == 45;\n}', 'b == 46;\n}'),
    ('v_upper', 'if k < hi && text[k] == 118 {\n    k = k + 1;\n  }\n  let e1', 'if k < hi && (text[k] == 118 || text[k] == 86) {\n    k = k + 1;\n  }\n  let e1'),
    ('core_16_digits', 'e1 - k > 15', 'e1 - k > 16'),
    ('patch_no_digit_check', 'if e3 == e2 + 1 || e3 - (e2 + 1) > 15 {', 'if e3 - (e2 + 1) > 15 {'),
    ('pre_empty_ok', 'if e == k + 1 {\n      return no_semver();\n    }\n    has_pre', 'if e == k {\n      return no_semver();\n    }\n    has_pre'),
    ('no_build', 'if k < hi && text[k] == 43 {', 'if k < hi && text[k] == 44 {'),
    ('trailing_ok', 'if k != hi {\n    return no_semver();', 'if k > hi {\n    return no_semver();'),
    ('minor_swap', 'if l.minor < r.minor {', 'if l.minor > r.minor {'),
    ('pre_rank', 'if l.has_pre {\n      return -1;', 'if l.has_pre {\n      return 1;'),
    ('num_vs_text', 'if xn {\n          return -1;', 'if xn {\n          return 1;'),
    ('zeros_ignored', 'let xs: i64 = zeros_end(x, xa, xb);', 'let xs: i64 = xa;'),
    ('num_len_order', 'if xb - xs < yb - ys {', 'if xb - xs > yb - ys {'),
    ('text_prefix', 'if ya + q == yb {\n      return 1;\n    }\n    return -1;', 'if ya + q == yb {\n      return 1;\n    }\n    return 1;'),
    ('fewer_ids_greater', 'if xe == xhi {\n      return -1;', 'if xe == xhi {\n      return 1;'),
    ('pick_keeps_v', 'if lo < hi && value[lo] == 118 {\n    lo = lo + 1;', 'if lo < hi && value[lo] == 119 {\n    lo = lo + 1;'),
    ('channel_swap', 'if string_eq(value, "stable") {\n    return 2;', 'if string_eq(value, "stable") {\n    return 1;'),
    ('dir_untrimmed', 'return string_from(subview(dir, lo, hi));', 'return string_from(dir);'),
    ('dotdot_kept', 'if last_slash == i || dots == 1 {', 'if last_slash == i {'),
    ('above_dropped', 'if above && allow_above {', 'if above && !allow_above {'),
    ('win_as_posix', 'if platform == 1 {\n    return win_join(home);', 'if platform == 9 {\n    return win_join(home);'),
    # equivalent edits dropped (NOTES): root 3 -> 2 after `X:\` (the separator run is skipped), the `\r$` strip (`\r`
    # is in the trim set, so the trims remove it anyway)
    ('win_drive_sep_dropped', 'root = 3;\n      out = string_push_char(move out, 92);', 'root = 3;'),
    ('managed_darwin', 'if platform == 0 {\n    return "/Library', 'if platform == 2 {\n    return "/Library'),
    ('cut_splits_pair', 'if b >= 240 {\n    return 2;', 'if b >= 248 {\n    return 2;'),
    ('title_hash_only', 'text[s] == 35 && text[s + 1] == 32', 'text[s] == 35'),
    ('name_keeps_ext', 'return title_cut(name, bs, dot - 1);', 'return title_cut(name, bs, dot);'),
    ('title_skip_text', '      break;\n    }\n    s = e + 1;', '    }\n    s = e + 1;'),
    ('dot_first_kept', 'if dot > bs + 1 {', 'if dot > bs {'),
    ('slash_only', "name[bs - 1] != 47 && name[bs - 1] != 92\n    invariant 0", "name[bs - 1] != 47\n    invariant 0"),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (Mac only so far; the PC remeasure is owed)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'allocs per round; overlap = the hand and Pruv round times overlap)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                overlap = min(j['times']) <= max(h['times']) and min(h['times']) <= max(j['times'])
                print(f"  {lane[:-5]:<9} {n:<16} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f" overlap {'yes' if overlap else 'no'}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
