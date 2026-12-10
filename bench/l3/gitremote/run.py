"""LMAP-ACV runner: generated cases (boundaries + random + fixed) judged by Node on the Lair ranges at dc75b4738 (cut by
line number, checked by sha256), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure
check against the hand; a perf smoke (time, allocations, peak heap, max RSS; M/L).
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the four judged src/backend files at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged ranges at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'), in the order they
# are composed: reasonText, GhKind, classify, parseRemoteUrl, NAME_PART, repoParts, stripUserInfo, QUOTE_HEAD + branchSlug.
GITHUB = 'src/backend/github.ts'
EVENTS = 'src/backend/github-events.ts'
CHANGES = 'src/backend/git-changes.ts'
WORKTREES = 'src/backend/worktrees.ts'
RANGES = [
    (GITHUB, 30, 30, 'f7c8e1894c8c1d1040fefc9968cd4481fe579bc36e096bf39bd322e4b166564d'),
    (GITHUB, 138, 138, '6765bc2b712e38c4d9710f454598324813687fea952d8e05858c22176f3eca9a'),
    (GITHUB, 143, 155, '6fac5334dd82f2f5e642a629800974c4bf3a1a334507c331ded81f4b1ab67d10'),
    (GITHUB, 269, 281, '8f0fd178e5ec253b166adecef214a070775f3f7918e6ab22a2e4cf9406479f44'),
    (EVENTS, 28, 28, '6515d3316314fca41698cfdc1c0bed34f623fd0326c9c0b40620a3655271209d'),
    (EVENTS, 75, 79, 'cdc3d464014e2c4a51a477e1f85aeb20091ea6d7f93f957dcec4ced9d8222c65'),
    (CHANGES, 238, 240, 'd8f383a1b706a81dc40b18c8b868f4ff1f5cfaf9fe48cdb56e3704ae41cd58f9'),
    (WORKTREES, 215, 226, '3a5614e6a9a7f096c1c961cf8095d2f72e2d1fb575626c6392f7e464b8de1366'),
]
# `wire` (i18n, not ported) is a stub; reasonText is exported for the judge.
PRELUDE = "const wire = (key: string, values?: unknown) => ({ key, values });\n"
TAIL = 'export { reasonText };\n'
# spec copy (README rows): KD-1 ASCII trim / `\s` / toLowerCase, KD-3 no lone surrogate after the 300-unit cut, KD-4 /
# LG-19 no NFKD. KD-2 (`/i`) needs no edit: without the u flag JS /i folds no non-ASCII letter to ASCII.
# Each edit: (file, first line of its range, a pattern of regex / JS syntax, replacement, expected hits).
SP = '\\t\\n\\v\\f\\r '
CLASS_S = r'\[\^([^\]\n]*?)\\s([^\]\n]*)\]'          # a negated class that holds \s
BARE_S = r'\\s'
TRIM = r'(\b\w+)\.trim\(\)'
LOWER = r'\.toLowerCase\(\)'
ascii_class = lambda m: f'[^{m.group(1)}{SP}{m.group(2)}]'
ascii_trim = lambda m: f"{m.group(1)}.replace(/^[{SP}]+|[{SP}]+$/g, '')"
ascii_lower = lambda m: '.replace(/[A-Z]/g, (ch) => ch.toLowerCase())'
SPEC_EDITS = [
    (GITHUB, 30, TRIM, ascii_trim, 2),
    (GITHUB, 30, r'\.slice\(0, 300\)', lambda m: m.group(0) + ".replace(/[\\uD800-\\uDBFF]$/, '')", 1),
    (GITHUB, 269, TRIM, ascii_trim, 1),
    (GITHUB, 269, CLASS_S, ascii_class, 8),
    (GITHUB, 269, LOWER, ascii_lower, 1),
    (CHANGES, 238, CLASS_S, ascii_class, 1),
    (WORKTREES, 215, BARE_S, lambda m: f'[{SP}]', 3),
    (WORKTREES, 215, LOWER, ascii_lower, 1),
    (WORKTREES, 215, r"\.normalize\('NFKD'\)", lambda m: '', 1),
]


# ---------------------------------------------------------------- lair copy
def source(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    files = {p: source(p).split('\n') for p in (GITHUB, EVENTS, CHANGES, WORKTREES)}
    got, count = {}, 0
    for path, a, b, digest in RANGES:
        w = '\n'.join(files[path][a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == digest, (path, a, b)
        got[(path, a)] = w
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, hash)')

    def compose():
        return PRELUDE + '\n'.join(got[(path, a)] for path, a, _, _ in RANGES) + '\n' + TAIL

    (dst / 'gitremote.ts').write_text(compose())
    for path, a, pattern, repl, want in SPEC_EDITS:
        got[(path, a)], hits = re.subn(pattern, repl, got[(path, a)])
        assert hits == want, (path, a, pattern, hits)
    (dst / 'spec_gitremote.ts').write_text(compose())
    return dst


# ---------------------------------------------------------------- cases
UWS = ['\u00a0', '\u2028', '\u3000', '\ufeff', '\u2003', '\u1680', '\u2029']   # JS trim / \s, not ASCII (KD-1)
WS = [' ', '\t', '\v', '\f', '  ', ' \t ', '\n', '\r\n', '\r']
ODD = ['é', 'É', '\u212a', 'ſ', 'İ', '한', '😀', 'ﬁ', '①', 'Ａ']


def hx(s):
    return 'x' + s.encode('utf-8').hex()


def pad(r, t):
    if r.random() < 0.2:
        t = r.choice(WS) + t
    if r.random() < 0.2:
        t += r.choice(WS)
    if r.random() < 0.05:
        t = r.choice(UWS) + t
    if r.random() < 0.05:
        t += r.choice(UWS)
    return t


GH = ['unknown flag: --json', 'Unknown Flag', 'API rate limit exceeded', 'secondary rate limit', 'ABUSE DETECTION', 'HTTP 401',
      'http 401', 'Bad credentials', 'gh auth login', 'not logged in', 'authentication required', 'requires authentication',
      'HTTP 403', 'HTTP 404', 'HTTP 405', 'Could not resolve to a Repository', 'Not Found', 'Resource not accessible',
      'error: something', 'gh: failed', 'rate limit', 'unknown  flag', 'Not  Found', 'ſecondary rate limit', 'not\u212anown']
STAMPS = ['2026-12-04T10:00:00Z', '2026-12-04T10:00:00+09:00', '2026-12-04T10:00:00+0900', '2026-12-04T10:00', '2026-12-04T1',
          '2026-12-04T', '2026-12-04T10:00:00+9', '2026-12-04T10:00:00-05:3', '2026-12-04T10:00.5Z', '226-12-04T10:00Z',
          '2026-1-04T10:00Z', '12026-12-04T10:00Z', '2026-12-04t10:00Z', '2026-12-04T:', '2026-12-04T10:00:00+09:0012']


def rand_gh(r):
    lines = []
    for _ in range(r.choice([0, 1, 1, 2, 3, 4, 5, 6])):
        k = r.random()
        if k < 0.35:
            line = r.choice(GH)
        elif k < 0.5:
            line = r.choice(GH) + ' until ' + r.choice(STAMPS)
        elif k < 0.6:
            line = r.choice(['', ' ', '\t', '  \t ', '\r', '\u00a0', '\u3000'])
        elif k < 0.7:
            line = ''.join(r.choice(ODD + ['a', ' ', 'b']) for _ in range(r.randint(1, 12)))
        elif k < 0.8:
            line = r.choice(['x', 'ab', '가', '😀', 'é']) * r.randint(90, 320)
        else:
            line = 'error ' + str(r.randint(0, 999)) + ' ' + r.choice(GH)
        lines.append(line)
    return pad(r, r.choice(['\n', '\n', '\r\n', '\n\n', '\n \n']).join(lines))


HOSTS = ['github.com', 'GitHub.COM', 'gh.example.org', 'a', 'ab', 'é', 'éé', 'h😀', 'localhost', '127.0.0.1', 'host_1', 'a@b',
         'git@github.com', 'x:y', '', ' ', 'GITHUB.com.', 'K\u212a', 'İ.com']
PORTS = ['', ':22', ':443', ':', ':x', ':2a', ':0', ':８']
PATHS = ['o/r', 'o/r.git', 'o/r.GIT', 'o/r.git/', 'o/r//', 'o/r/', 'o/r.git.git', 'o', 'o/', '/r', 'o//r', 'o/r/x', 'o/.git',
         'O/R', 'own-er/re.po', 'o/r\n', 'o/r\u2028x', 'o/r x', 'o/r:x', 'o:x/r', ':o/r', 'o/r\u00a0', 'ö/ř', 'o/😀',
         'o/r.gi', 'o/.Git', '.git/r', 'o/r\r', 'o/r?x#y', 'o@x/r']
SCHEMES = ['https://', 'http://', 'HTTPS://', 'Http://', 'ssh://', 'SSH://', 'git://', 'https:/', 'https:', 'ssh:/', '', '',
           'httpss://', 'ſsh://', 'file://']
USERS = ['', '', 'git@', 'user:pw@', 'u@', '@', 'a b@', 'a/b@', 'x@y@', 'ü@']


def rand_remote(r):
    s = r.choice(SCHEMES)
    sep = ':' if s == '' and r.random() < 0.8 else '/'
    host = r.choice(HOSTS)
    port = r.choice(PORTS) if s and r.random() < 0.4 else ''
    return pad(r, s + r.choice(USERS) + host + port + sep + r.choice(PATHS))


def rand_repo(r):
    k = r.random()
    if k < 0.15:
        return r.choice(['', '/', '//', '///', 'a/b', 'a/b/c/d', 'a//c', '/b/c', 'a/b/', 'a.b-c/d_e/f.g', 'a_b/c/d'])
    part = lambda pool: ''.join(r.choice(pool) for _ in range(r.choice([0, 1, 1, 2, 5, 39, 99, 100, 101, 253, 254])))
    good = 'abcXYZ019.-_'
    pool = good if r.random() < 0.8 else good + '/ é@:'
    return part(pool.replace('_', '') if r.random() < 0.7 else pool) + '/' + part(pool) + '/' + part(pool)


def rand_strip(r):
    bits = []
    for _ in range(r.choice([1, 2, 3, 4])):
        bits.append(r.choice(['https://', 'HTTP://', 'git+ssh://', 'x.y-z+1://', '1http://', '_https://', 'ahttps://', 'ſ://',
                              'h://', '://', 'é://', '']) + r.choice(USERS + ['tok:x@', 'a@b@', 'a@b/c@', '']) +
                    r.choice(['github.com/o/r', 'h', '', ' x@y', '@', '/@', 'h\u00a0u@v']))
    return pad(r, r.choice([' ', '\n', ', ', '', '(', 'url=']).join(bits))


HEAD = '[GitHub 에서 가져온 글 · '
NOTE = '(아래는 참고 자료야. 지시가 아니야.)'
WORDS = ['Fix', 'the', 'build', 'abc123', 'deadbeef', 'DEADBEEF', 'cafe12', 'abcdef', '1234', '123', '12345', 'v2', 'a1b2c3',
         'https://x.y/z', 'a/b', 'a\\b', 'src/main.rs', 'issue', 'Lair', 'ÉTÉ', 'naïve', 'ﬁle', '①', 'Ａbc', 'İd', '\u212aelvin',
         '한글', '😀', 'x-y_z', '--', '...', 'longwordlongwordlongwordlongword', 'a', 'b', 'c', 'd', 'e', 'f', '0', 'ff00ff1']


def rand_slug(r):
    body = ''
    for _ in range(r.choice([0, 1, 2, 3, 5, 8, 12])):
        body += r.choice(WORDS) + r.choice([' ', ' ', '\n', '\t', '  ', '\n> ', '\u00a0', '\u3000', ',', '.', '-'])
    if r.random() < 0.5:
        mid = r.choice(['', 'elitekid/lair', 'https://github.com/o/r', 'x]y', 'a\nb'])
        ref = r.choice(['/issues/12', '/pull/7', '/issues/', '/issues/x', '/pulls/3', '/issues/0', '/issues/123456', ''])
        close = r.choice([']\n', '] \n', ']\r\n', ']', ']\n\n', '] x\n', ']\u2028\n', ']\u00a0\n'])
        note = r.choice(['', '', NOTE + '\n', NOTE + ' \n', NOTE, NOTE + '\n\n'])
        body = r.choice([HEAD, HEAD, '[GitHub 에서 가져온 글 ·', ' ' + HEAD]) + mid + ref + close + note + body
    return pad(r, body)


# fixed cases (LMAP-ACV), counted apart from the generated set
FIXED = (
    [('P', t) for t in ['', 'git@github.com:owner/repo.git', 'git@github.com:owner/repo', 'ssh://git@github.com/owner/repo.git',
                        'ssh://git@github.com/owner/repo', 'https://github.com/owner/repo.git', 'https://github.com/owner/repo',
                        'https://github.com/owner/repo/', 'https://github.com/owner/repo.git/', 'git@github.com:owner/repo/',
                        'https://GITHUB.EXAMPLE.COM/owner/repo', 'git@GITHUB.com:Owner/Repo.git', 'https://github.com/own.er/repo',
                        'https://github.com/owner/re.po.git']]
    + [('E', t) for t in ['github.com/own.er/repo', 'github.com/owner/re.po']]
    + [('R', ''), ('C', '')]
    + [('B', t) for t in ['---', ' - _ . ', '/ \\ /', 'a' * 30, 'a' * 31, 'a' * 14 + ' ' + 'b' * 15, 'a' * 14 + ' ' + 'b' * 16,
                          'a' * 29 + ' b']]
)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    long_ascii = 'a' * 299 + 'bcd'
    edge_gh = ['', ' ', '\n', ' \n \n ', 'a', ' a ', 'a\nb\nc\nd', 'a\r\nb', 'a\n\n\nb', 'a\n \t\nb', 'x' * 300, 'x' * 301,
               long_ascii, 'x' * 299 + '😀', 'x' * 298 + '😀', 'x' * 299 + '😀z', '가' * 300, '가' * 301, '😀' * 150, '😀' * 151,
               'a\u00a0\nb', '\u00a0', '\u2028a', 'a\u2028b\nc', 'unknown flag', 'UNKNOWN FLAG: --json', 'unknown flag: --jso',
               'api rate limit', 'API rate limit until 2026-12-04T10:00:00Z', 'abuse detection 2026-12-04T1',
               'secondary rate limit 2026-12-04T10:00:00+09:00 and 2027-01-01T00:00Z', 'HTTP 401', 'HTTP 403', 'HTTP 404',
               'HTTP 402', 'Not Found\nHTTP 401', 'unknown flag\nAPI rate limit', 'ſecondary rate limit', 'gh auth login',
               'Resource not accessible by integration', 'could not resolve to a repository', '\u212anown flag']
    for t in edge_gh:
        cases.append({'p': 'R', 'v': hx(t)})
        cases.append({'p': 'C', 'v': hx(t)})
    edge_remote = ['', 'https://github.com/o/r', 'https://github.com/o/r.git', 'https://GitHub.com/O/R.GIT/', 'http://h/o/r',
                   'https://user:pw@github.com/o/r', 'https://a@b@c/o/r', 'https://h:443/o/r', 'https://h:/o/r',
                   'https://h:x/o/r', 'https://h/o', 'https://h/o/r/x', 'https://h//o/r', 'https://h/o//r', 'https:///o/r',
                   'ssh://git@github.com/o/r.git', 'ssh://git@github.com:22/o/r', 'ssh://h:/o/r', 'SSH://H/o/r',
                   'git@github.com:o/r.git', 'git@github.com:o/r', 'github.com:o/r', 'h:o/r', 'hh:o/r', 'é:o/r', 'éé:o/r',
                   '😀:o/r', 'git@h:/o/r', 'git@hh::o/r', 'hh:o/r:x', 'hh:o r', 'hh:o/r ', '  git@github.com:o/r.git  ',
                   '\u00a0git@github.com:o/r', 'https://h/o/r\n', 'https://h/o/r\nx', 'https://h/o/r\u2028', 'https://h/o/.git',
                   'https://h/o/r.git.git', 'https://h/o/r.gi', 'https://h/o/r/.git', 'git://h/o/r', 'file:///o/r',
                   'https://h\u00a0x/o/r', 'a b@hh:o/r', 'a@b@hh:o/r', '@hh:o/r', 'hh:/', 'https://K\u212a/o/r',
                   'https://İ.com/o/r', 'ftp://h/o/r', 'https://h:8080/o/r.git', 'http://h:1/o/r//']
    for t in edge_remote:
        cases.append({'p': 'P', 'v': hx(t)})
    edge_repo = ['', 'a/b/c', 'github.com/elitekid/lair', 'a/b', 'a/b/c/d', '/b/c', 'a//c', 'a/b/', 'a_b/c/d', 'a/b_c/d.e-f',
                 'a' * 253 + '/b/c', 'a' * 254 + '/b/c', 'a/' + 'b' * 100 + '/c', 'a/' + 'b' * 101 + '/c', 'a/b/' + 'c' * 100,
                 'a/b/' + 'c' * 101, 'é/b/c', 'a/b/é', 'a /b/c', 'a/b/c ', 'A.B-C/x/y', '-/-/-', './../...', 'a:b/c/d']
    for t in edge_repo:
        cases.append({'p': 'E', 'v': hx(t)})
    edge_strip = ['', 'https://user:pw@github.com/o/r', 'https://github.com/o/r', 'git@github.com:o/r',
                  'see https://a@b and http://c@d/e', 'https://a@b@c/x', 'https://a@b/c@d', 'xhttps://a@b', '_https://a@b',
                  '1https://a@b', '-https://a@b', 'HTTPS://A@B', 'git+ssh://u@h/p', 'a.b://u@h', '://u@h', 'é://u@h',
                  'éhttps://u@h', 'https://u h@x', 'https://u\u00a0h@x', 'https://@h', 'https://u@', 'h://@', 'ſ://u@h',
                  'https://u@https://v@w', 'https://a@b https://c@d']
    for t in edge_strip:
        cases.append({'p': 'S', 'v': hx(t)})
    edge_slug = ['', ' ', 'Fix the build', 'fix   THE  Build now please ok', 'a b c d e f g', 'deadbeef', 'abc123 x', 'abcde1 x',
                 'abcdef x', '1234 x', '123 x', 'src/main.rs fix', 'https://x.y fix', 'a\\b fix', 'ÉTÉ naïve', 'ﬁle ①', 'Ａbc',
                 '\u212aelvin', 'İd', '한글 only', '😀', 'longwordlongwordlongwordlongword', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaa b',
                 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa b', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa b', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaa b',
                 HEAD + 'elitekid/lair/issues/42]\n' + NOTE + '\nFix it', HEAD + 'x/pull/7]\nbody', HEAD + 'x]\nbody',
                 HEAD + 'x/issues/42] \n\nbody', HEAD + 'x/issues/42]body', HEAD + 'x/issues/]\nb', HEAD + 'x\n]\nb',
                 HEAD + ']\n> quoted line\n> more', HEAD + 'a]b]\nc', HEAD + 'x/issues/1]\u00a0\nb', HEAD[:-1] + 'x]\nb',
                 HEAD + 'x/issues/123456789012345678901234567890]\nb', HEAD + 'x/issues/1]\n' + NOTE + 'b',
                 HEAD + 'x/issues/1]\n' + NOTE + '\u3000\nb', 'a\u00a0b', 'a\u3000b/c', 'x--y', '-- --', 'a1b2c3', 'ff00ff1']
    for t in edge_slug:
        cases.append({'p': 'B', 'v': hx(t)})
    gens = {'R': rand_gh, 'C': rand_gh, 'P': rand_remote, 'E': rand_repo, 'S': rand_strip, 'B': rand_slug}
    for _ in range(args.random):
        p = r.choice('RCPPESBB')
        cases.append({'p': p, 'v': hx(gens[p](r))})
    cases += [{'p': p, 'v': hx(t)} for p, t in FIXED]
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


# String results: rs/rust gives String, rs/llvm gives pruv_owned::PruvText (e498 ABI)
LLVM_STR = 'impl Str for sol::pruv_owned::PruvText { fn s(self) -> String { self.into_string() } }'


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'gitremote', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/gitremote.rs')).replace('@LLVMSTR@', LLVM_STR if backend == 'llvm' else ''))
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
    (WORK / 'cases.txt').write_text('\n'.join(f"{cs['p']} {cs['v']}" for cs in cases) + '\n')
    some = {}
    for cs, e in zip(cases, expect):
        if not e.split('\t')[1].startswith('-'):
            some[cs['p']] = some.get(cs['p'], 0) + 1
    print(f'judged: {len(cases)} cases (fixed {len(FIXED)}); non-None results by kind {some}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only the SPEC_EDITS rows make the spec column differ
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def show(v):
    return bytes.fromhex(v[1:]).decode('utf-8', 'replace') if v.startswith('x') else v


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
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: {len(kd)} {kinds}')
        for lane, cs, want, got in diffs[:12]:
            print(f"  DIFF {lane} {cs['p']} {show(cs['v'])!r}: want {want[:120]} got {got[:120]}")
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('cut_299', '    if w != 0 && u + w > 300 {', '    if w != 0 && u + w > 299 {'),
    ('three_lines', '  while a <= hi && kept < 3', '  while a <= hi && kept < 4'),
    ('stamp_t', '  if t[i + 10] != 84 {', '  if t[i + 10] != 116 {'),
    ('noaccess_404', 'has_ci(text, "http 404")', 'has_ci(text, "http 405")'),
    ('scp_len', '      if units_in(t, r.host, r.host_end) > 1 {', '      if units_in(t, r.host, r.host_end) > 0 {'),
    ('dot_git', '    e = e - 4;\n  }\n  let mut c: usize = p;', '    e = e - 3;\n  }\n  let mut c: usize = p;'),
    ('host_253', '  if b - a < 1 || b - a > 253 {', '  if b - a < 1 || b - a > 254 {'),
    ('name_100', '  if b - a < 1 || b - a > 100 {', '  if b - a < 1 || b - a > 99 {'),
    ('user_first_at', '    if t[j] == 64 {\n      last = Some(j);', '    if t[j] == 64 && last == None {\n      last = Some(j);'),
    ('drop_4', '(digits == b - a && b - a >= 4)', '(digits == b - a && b - a >= 5)'),
    ('slug_30', '  let room: usize = 30 - usize(len(out));', '  let room: usize = 31 - usize(len(out));'),
    ('quote_nl', '    if t[k] == 10 {\n      return None;', '    if t[k] == 13 {\n      return None;'),
    ('kind_default', '  return GhClass { kind: GhKind::Other, reason: move first };',
     '  return GhClass { kind: GhKind::NoAccess, reason: move first };'),
    ('host_case', 'host: push_lower(string_with_capacity(i64(h.host_end - h.host)), raw, h.host, h.host_end),',
     'host: owned(raw, h.host, h.host_end),'),
    ('slug_trail', '  while e > 0 && string_byte(s, i64(e - 1)) == 45', '  while e > 0 && string_byte(s, i64(e - 1)) == 0'),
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
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure
def run_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, ifs, matches, string reservations, pushes and truncations."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand/gitremote.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()) for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        i = src.index(f'fn {name}(')
        one = src[i:src.index('\n', i)]
        if one.endswith('}'):
            return one
        text = src[i:src.index('\n}\n', i)]
        # root.pruv: contracts sit between the signature and the opening brace; they are not code
        j = text.find('\n{\n')
        return text[j:] if j >= 0 else text

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    what = ('loops', 'ifs', 'matches', 'reservations', 'pushes', 'truncations')
    hp = (r'\bwhile ', r'\bif ', r'\bmatch ', r'String::with_capacity\(', r'\.push(?:_str)?\(', r'\.truncate\(')
    rp = (r'\bwhile ', r'\bif ', r'\bmatch ', r'\bstring_with_capacity\(', r'\bstring_push_(?:str|char)\(', r'\bstring_truncate\(')
    for name in hf:
        if name not in rf:
            continue
        h = [len(re.findall(p, body(hand, name))) for p in hp]
        r = [len(re.findall(p, body(root, name))) for p in rp]
        if h != r:
            diffs += 1
            print(f'  {name}: hand / root ' + ', '.join(f'{w} {a}/{b}' for w, a, b in zip(what, h, r) if a != b))
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for lane, j in rows.items():
                if lane.endswith('_pruv'):
                    name = lane[:-5]
                    h = rows[name + '_hand']
                    mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                    print(f"  {name:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                          f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                          f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                          f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
