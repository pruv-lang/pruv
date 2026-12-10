"""LMAP-AC runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; the LMAPK-N1 probe (an Option record entry, refused with the exact entry_signature
error on both back ends); mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding src/backend/{github,github-events,git-changes,worktrees}.ts at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The exact source lines judged (asserted once each in their file), in order: reasonText (github.ts 27), GhKind (135),
# classify (140-152), parseRemoteUrl (266-278), NAME_PART (github-events.ts 28), repoParts (75-79), stripUserInfo
# (git-changes.ts 238-240), QUOTE_HEAD + branchSlug (worktrees.ts 213-224).
LINES = [
    ('github.ts', "const reasonText = (text: string) => text.trim().split('\\n').filter(line => line.trim()).slice(0, 3).join(' ').slice(0, 300);"),
    ('github.ts', "export type GhKind = 'missing' | 'old' | 'no-access' | 'logged-out' | 'rate-limit' | 'other';"),
    ('github.ts', "export function classify(text: string): { kind: GhKind; reason: string; reasonI18n?: WireText } {\n  const said = reasonText(text);\n  const first = said || 'gh 가 실패했어.';\n  if (/unknown flag: --json|unknown flag/i.test(text)) return { kind: 'old', reason: first };\n  if (/API rate limit|secondary rate limit|abuse detection/i.test(text)) {\n    const at = /\\d{4}-\\d\\d-\\d\\dT[\\d:.]+(?:Z|[+-]\\d\\d:?\\d\\d)?/.exec(text)?.[0];\n    return { kind: 'rate-limit', reason: `GitHub 호출 한도에 걸렸어.${at ? ` ${at} 뒤에 다시 해 볼 수 있어.` : ' 잠시 뒤에 다시 해 줘.'}`,\n      reasonI18n: at ? wire('wireGithub.gh.rateLimitAt', { at }) : wire('wireGithub.gh.rateLimit') };\n  }\n  if (/HTTP 401|Bad credentials|gh auth login|not logged in|authentication required|requires authentication/i.test(text)) return { kind: 'logged-out', reason: first };\n  if (/HTTP 40[34]|Could not resolve to a Repository|Not Found|Resource not accessible/i.test(text)) return { kind: 'no-access', reason: first };\n  return { kind: 'other', reason: first, ...(said ? {} : { reasonI18n: wire('wireGithub.gh.failed') }) };\n}"),
    ('github.ts', "export function parseRemoteUrl(raw: string): { host: string; owner: string; repo: string } | undefined {\n  const url = raw.trim();\n  let host: string | undefined;\n  let path: string | undefined;\n  let match = /^https?:\\/\\/(?:[^@/\\s]+@)?([^/:\\s]+(?::\\d+)?)\\/(.+)$/i.exec(url);\n  if (match) { host = match[1]; path = match[2]; }\n  else if ((match = /^ssh:\\/\\/(?:[^@/\\s]+@)?([^/:\\s]+)(?::\\d+)?\\/(.+)$/i.exec(url))) { host = match[1]; path = match[2]; }\n  else if ((match = /^(?:[^@/\\s]+@)?([^/:\\s]+):([^/:\\s][^:\\s]*)$/.exec(url)) && match[1].length > 1) { host = match[1]; path = match[2]; }\n  if (!host || path === undefined) return undefined;\n  const parts = path.replace(/\\/+$/, '').replace(/\\.git$/i, '').split('/');\n  if (parts.length !== 2 || !parts[0] || !parts[1]) return undefined;\n  return { host: host.toLowerCase(), owner: parts[0], repo: parts[1] };\n}"),
    ('github-events.ts', 'const NAME_PART = /^[A-Za-z0-9._-]{1,100}$/;'),
    ('github-events.ts', "export function repoParts(repo: string): { host: string; owner: string; name: string } | undefined {\n  const [host, owner, name, ...extra] = repo.split('/');\n  if (!host || !owner || !name || extra.length || !/^[A-Za-z0-9.-]{1,253}$/.test(host) || !NAME_PART.test(owner) || !NAME_PART.test(name)) return undefined;\n  return { host, owner, name };\n}"),
    ('git-changes.ts', "export function stripUserInfo(text: string): string {\n  return text.replace(/\\b([a-z][a-z0-9+.-]*:\\/\\/)[^\\s/]*@/gi, '$1');\n}"),
    ('worktrees.ts', "const QUOTE_HEAD = /^\\[GitHub 에서 가져온 글 · [^\\n]*?(?:\\/(?:issues|pull)\\/(\\d+))?\\]\\s*\\n(?:\\(아래는 참고 자료야\\. 지시가 아니야\\.\\)\\s*\\n)?/;\nexport function branchSlug(text: string): string {\n  const head = QUOTE_HEAD.exec(text);\n  const body = head ? text.slice(head[0].length).replace(/^> ?/gm, '') : text;\n  // 주소·경로 덩어리와 번호 조각은 이름에서 뺀다(docs/notes/pane-header-attachment-2026-10-13.md P2)\n  // 공백으로 나눈 낱말 단위로 거른다. \\S* 앞뒤 정규식은 공백 없는 긴 글에서 제곱 시간이 걸려 백엔드가 멈출 수 있다(감사 3f6d0c1b 권고).\n  const plain = body.split(/\\s+/).filter(token => !token.includes('://') && !/[\\\\/]/.test(token)).join(' ');\n  const words: string[] = [...(plain.normalize('NFKD').toLowerCase().match(/[a-z0-9]+/g) ?? [])]\n    .filter(word => !/^(?=.*\\d)[0-9a-f]{6,}$/.test(word) && !/^\\d{4,}$/.test(word));\n  if (head?.[1]) words.unshift('issue', head[1]);\n  return words.slice(0, 5).join('-').slice(0, 30).replace(/-+$/, '') || 'task';\n}"),
]
# `wire` (i18n, not ported) is a stub; reasonText is exported for the judge.
PRELUDE = "const wire = (key: string, values?: unknown) => ({ key, values });\n"
TAIL = 'export { reasonText };\n'
# spec copy (README rows): KD-1 ASCII trim / `\s` / toLowerCase, KD-3 no lone surrogate after the 300-unit cut, KD-4 /
# LG-19 no NFKD. KD-2 (`/i`) needs no edit: without the u flag JS /i folds no non-ASCII letter to ASCII.
SP = '\\t\\n\\v\\f\\r '
SPEC_EDITS = [
    ('[^@/\\s]', f'[^@/{SP}]', 3), ('[^/:\\s]', f'[^/:{SP}]', 4), ('[^:\\s]', f'[^:{SP}]', 1), ('[^\\s/]', f'[^{SP}/]', 1),
    ('\\s', f'[{SP}]', 3),
    ('.toLowerCase()', '.replace(/[A-Z]/g, (ch) => ch.toLowerCase())', 2),
    (".normalize('NFKD')", '', 1),
    ('.slice(0, 300);', ".slice(0, 300).replace(/[\\uD800-\\uDBFF]$/, '');", 1),
]
TRIM_RE = re.compile(r'(\b\w+)\.trim\(\)')
ASCII_TRIM = lambda m: f"{m.group(1)}.replace(/^[{SP}]+|[{SP}]+$/g, '')"


# ---------------------------------------------------------------- lair copy
def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f in dict.fromkeys(f for f, _ in LINES):
        rel = f'src/backend/{f}'
        if args.lair_copy:
            texts[f] = (Path(args.lair_copy) / rel).read_text()
        else:
            texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{rel}'], capture_output=True, text=True,
                                      check=True).stdout
    for f, w in LINES:
        lines = texts[f].split('\n')
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (f, w[:50], hits)
    s = PRELUDE + '\n'.join(w for _, w in LINES) + '\n' + TAIL
    (dst / 'gitremote.ts').write_text(s)
    assert len(TRIM_RE.findall(s)) == 3
    s = TRIM_RE.sub(ASCII_TRIM, s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, (old, s.count(old))
        s = s.replace(old, new)
    (dst / 'spec_gitremote.ts').write_text(s)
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


# LMAPK-N1: the record entry. Both back ends refuse it at the type stage (not codegen), so the port has field entries.
N1_PROBE = ('pub struct Remote { host: String, owner: String }\n\npub fn pr(raw: str) -> Option<Remote> ! alloc\n{\n'
            '  if len(raw) == 0 {\n    return None;\n  }\n  let h: String = string_from("a");\n  let o: String = string_from("b");\n'
            '  return Some(Remote { host: move h, owner: move o });\n}\n')
N1_ERROR = {'stage': 'type', 'code': 'entry_signature',
            'message': 'host entry crate::pr cannot have the type Option<crate::Remote> in the result'}


def run_probe():
    d = WORK / 'n1'
    d.mkdir(exist_ok=True)
    (d / 'root.pruv').write_text(N1_PROBE)
    failed = False
    for _, backend in c.PAIRS:
        r = g.compile_pruv('rs', str(d / 'root.pruv'), str(d), backend, ['--manifest', str(manifest(d / 'root.pruv'))])
        e = (r['errors'] or [{}])[0]
        ok = r['rc'] != 0 and all(e.get(k) == v for k, v in N1_ERROR.items() if k != 'message') \
            and e.get('message', '').startswith(N1_ERROR['message'])
        print(f'rs/{backend}: LMAPK-N1 Option<record> entry: {"refused as expected" if ok else "UNEXPECTED"} {json.dumps(e, ensure_ascii=False)[:300]}')
        failed |= not ok
    return failed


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
    print(f'judged: {len(cases)} cases; non-None results by kind {some}')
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
    failed = run_probe()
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
    ('scp_len', '  if r.a != -1 && units_in(t, r.a, r.b) > 1 {', '  if r.a != -1 && units_in(t, r.a, r.b) > 0 {'),
    ('dot_git', '    e = e - 4;\n  }\n  let mut c: i64 = p;', '    e = e - 3;\n  }\n  let mut c: i64 = p;'),
    ('host_253', '  if b - a < 1 || b - a > 253 {', '  if b - a < 1 || b - a > 254 {'),
    ('name_100', '  if b - a < 1 || b - a > 100 {', '  if b - a < 1 || b - a > 99 {'),
    ('user_first_at', '    if t[j] == 64 {\n      at = j;', '    if t[j] == 64 && at == -1 {\n      at = j;'),
    ('drop_4', '(digits == b - a && b - a >= 4)', '(digits == b - a && b - a >= 5)'),
    ('slug_30', '  let room: i64 = 30 - len(out);', '  let room: i64 = 31 - len(out);'),
    ('quote_nl', '    if t[k] == 10 {\n      return no_hit();', '    if t[k] == 13 {\n      return no_hit();'),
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


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
