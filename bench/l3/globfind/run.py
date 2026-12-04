"""LMAP-BD runner: generated cases (boundaries + random) judged by Node on the Lair source at 7afd7290, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '7afd7290'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells (M: 20 globs, 64 KB text, 1 token; L: 2,000 globs, 4 MB, 10,000 tokens)')
ap.add_argument('--rustc-arg', action='append', default=[], help='extra rustc flag for the runner (e.g. a layout check: -Cllvm-args=-align-loops=64)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/project-files.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/globfind.rs'

# The exact source lines judged, in order; each piece asserted once against the file at LAIR_COMMIT: line 28
# (LINE_TEXT), 48-111 (splitGlobList, globSource, globRegexes), 133-145 (splitLines, replaceMatcher), 164-200
# (expandReplacement, clipLine, checkName, writeParts). lair.ts puts a PRELUDE before them (stand-ins for the names
# the lines use from elsewhere in the file and for `RegExp`, see judge.mjs) and one export line after.
FILE = 'src/backend/project-files.ts'
PIECES = [
    (FILE, r'''const LINE_TEXT = 300;'''),
    (FILE, r'''/** 쉼표로 나눈 글을 {} 안 쉼표는 나누지 않고 패턴 목록으로 만든다. */
function splitGlobList(text: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let current = '';
  for (const char of text) {
    if (char === '{') depth++;
    else if (char === '}' && depth > 0) depth--;
    if (char === ',' && depth === 0) { out.push(current); current = ''; } else current += char;
  }
  out.push(current);
  return out.map(item => item.trim()).filter(Boolean);
}

/** 글(glob) 조각을 정규식 원문으로. /, *, **, ?, [...], {a,b}를 VS Code 와 같게 읽는다. */
function globSource(glob: string): string {
  let out = '';
  for (let i = 0; i < glob.length; i++) {
    const char = glob[i];
    if (char === '*') {
      if (glob[i + 1] === '*') {
        const before = i === 0 || glob[i - 1] === '/';
        if (before && glob[i + 2] === '/') { out += '(?:.*/)?'; i += 2; }
        else if (i > 0 && glob[i - 1] === '/' && i + 2 >= glob.length) { out = out.slice(0, -1) + '(?:/.*)?'; i += 1; }
        else { out += '.*'; i += 1; }
      } else out += '[^/]*';
    } else if (char === '?') out += '[^/]';
    else if (char === '[') {
      const close = glob.indexOf(']', i + 2);
      if (close < 0) { out += '\\['; continue; }
      let body = glob.slice(i + 1, close);
      const negate = body[0] === '!' || body[0] === '^';
      if (negate) body = body.slice(1);
      out += `[${negate ? '^' : ''}${body.replace(/[\\\]^]/g, '\\$&')}]`;
      i = close;
    } else if (char === '{') {
      let depth = 0; let close = -1;
      for (let j = i; j < glob.length; j++) {
        if (glob[j] === '{') depth++;
        else if (glob[j] === '}' && --depth === 0) { close = j; break; }
      }
      if (close < 0) { out += '\\{'; continue; }
      const alternatives: string[] = []; let part = ''; depth = 0;
      for (const inner of glob.slice(i + 1, close)) {
        if (inner === '{') depth++;
        else if (inner === '}') depth--;
        if (inner === ',' && depth === 0) { alternatives.push(part); part = ''; } else part += inner;
      }
      alternatives.push(part);
      out += `(?:${alternatives.map(globSource).join('|')})`;
      i = close;
    } else out += char.replace(/[.+^$()|\\{}\]]/g, '\\$&');
  }
  return out;
}

/** 패턴 하나가 맞는 경로 정규식들. ./ 로 시작하면 맨 위 기준, 아니면 어디서든(패턴 앞에 **와 / 를 붙인 것과 그 뒤에 /** 를 더한 것 둘 다). */
function globRegexes(pattern: string): RegExp[] {
  const rooted = pattern.startsWith('./') || pattern.startsWith('/');
  let body = pattern.replace(/^\.?\//, '').replace(/\/+$/, '');
  if (!body) return [];
  if (!rooted && !body.startsWith('**/')) body = `**/${body}`;
  return [new RegExp(`^${globSource(body)}$`), new RegExp(`^${globSource(`${body}/**`)}$`)];
}'''),
    (FILE, r'''/** 줄 끝 문자를 뗀 줄과 줄 끝 문자를 따로 나눈다. 줄 번호는 index + 1 이다. */
function splitLines(text: string): { lines: string[]; seps: string[] } {
  const parts = text.split(/(\r\n|\n)/);
  const lines: string[] = []; const seps: string[] = [];
  for (let i = 0; i < parts.length; i += 2) { lines.push(parts[i]); seps.push(parts[i + 1] ?? ''); }
  return { lines, seps };
}

/** 바꾸기 식. 정규식이 아니면 찾기 글을 글자 그대로 본다. */
function replaceMatcher(query: string, regex: boolean, caseSensitive: boolean): RegExp {
  const source = regex ? query : query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  try { return new RegExp(source, caseSensitive ? 'g' : 'gi'); } catch { throw new WireError(wire('wireExtra.files.regexInvalid'), '정규식이 맞지 않아. 식을 확인해 줘.'); }
}'''),
    (FILE, r'''function expandReplacement(replacement: string, found: RegExpExecArray, line: string): string {
  return replacement.replace(/\$(\$|&|`|'|\d{1,2}|<[^>]*>)/g, (whole, token: string) => {
    if (token === '$') return '$';
    if (token === '&') return found[0];
    if (token === '`') return line.slice(0, found.index);
    if (token === "'") return line.slice(found.index + found[0].length);
    if (token.startsWith('<')) return found.groups ? (found.groups[token.slice(1, -1)] ?? '') : whole;
    const two = Number(token); const one = Number(token[0]);
    if (token.length === 2 && two >= 1 && two < found.length) return found[two] ?? '';
    if (one >= 1 && one < found.length) return (found[one] ?? '') + token.slice(1);
    return whole;
  });
}

/** 화면 줄긋기용으로 300자 안팎에서 자른 줄. 앞이 잘렸으면 그 길이(offset)를 함께 준다. */
function clipLine(line: string, start: number, end: number): { lineText: string; offset: number } {
  if (line.length <= LINE_TEXT) return { lineText: line, offset: 0 };
  const offset = end <= LINE_TEXT ? 0 : Math.max(0, Math.min(start - 60, line.length - LINE_TEXT));
  return { lineText: line.slice(offset, offset + LINE_TEXT), offset };
}

/** 이름 한 조각의 규칙(D4). 빈 이름·.·..·NUL·역슬래시·.git 은 거절한다. */
function checkName(name: string): void {
  if (!name || name === '.' || name === '..' || name.includes('\0') || name.includes('\\') || name.toLowerCase() === '.git' || name.length > 255) {
    throw new WireError(wire('wireExtra.files.nameInvalid'), '쓸 수 없는 이름이야. 빈 이름, ., .., \\ , .git 은 안 돼.');
  }
}

/** 쓰기 경로('/' 구분, 폴더 기준)를 조각으로 나눈다. 연 폴더 자신(빈 경로)은 대상이 아니다. */
function writeParts(path: string): string[] {
  const rel = path.replace(/\/+$/, '');
  if (!rel || rel.length > 4096) throw new WireError(wire('wireExtra.files.pathInvalid'), '쓸 수 없는 경로야.');
  const parts = rel.split('/');
  parts.forEach(checkName);
  return parts;
}
'''),
]

PRELUDE = '\n'.join([
    'const RegExp = class { constructor(source, flags) { this.src = source; this.flags = flags; } };',
    'class WireError extends Error { constructor(key, msg) { super(msg); this.key = key; } }',
    'const wire = k => k;',
])
EXPORTS = ('export { LINE_TEXT, splitGlobList, globSource, globRegexes, splitLines, replaceMatcher, expandReplacement, '
           'clipLine, checkName, writeParts };')
# spec.ts: the port's rules. KD-1 `trim()` of the ASCII white space only (JS also trims NBSP, U+2028, BOM, U+3000,
# ...); KD-3 a surrogate pair clipLine's `slice` cuts is left out (JS keeps the lone half at either end).
ASCII_TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
SPEC_EDITS = [
    ('return out.map(item => item.trim()).filter(Boolean);', f'return out.map(item => item{ASCII_TRIM}).filter(Boolean);'),
    ('return { lineText: line.slice(offset, offset + LINE_TEXT), offset };',
     'return { lineText: line.slice(offset, offset + LINE_TEXT).replace(/^[\\uDC00-\\uDFFF]|[\\uD800-\\uDBFF]$/g, \'\'), offset };'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (PRELUDE + the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    s = PRELUDE + '\n\n' + '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(s):
    return recipe([(s, 1)])


def units(s):
    return len(s.encode('utf-16-le')) // 2


def words(ws):
    return '/'.join('x' + hx(w) for w in ws) or '-'


def r_text(r, alpha, lo=0, hi=12):
    return ''.join(r.choice(alpha) for _ in range(r.randint(lo, hi)))


E = '😀'
# splitGlobList: commas in and out of braces, unbalanced braces (a `}` at depth 0 is kept), the ASCII spaces around
# items and the Unicode ones (KD-1: NBSP, U+3000, BOM, U+2028 are trimmed by JS, kept by the port)
L_PINS = ['', ',', ',,', ' , ', 'a', 'a,b', ' a , b ', 'a,,b', '{a,b}', '{a,b},c', 'a{b,{c,d}},e', '}a,b', '{{a,b}',
          '{a,b', 'a}b,c', '}}{,', '\t*.ts,\n**/x\r', '\x0bx\x0c', ' a', 'a　', '﻿b,c', ' ', ' ',
          '   ', '가,나', E + ',' + E, '{가,나},다', 'a, b ,c', ' ', '\x1c,\x85']
L_ALPHA = [',', ',', '{', '}', ' ', '\t', '\n', 'a', 'b', '*', '/', '.', '가', E, ' ', '　', '\x0b', '\r']
# globSource / globRegexes: every branch and its edges: `*` / `**` before and after `/`, `**` at the end after `/`
# (the `out.slice(0, -1)` cut, also right after a `**/` where it cuts the `?`), `[` without `]` or with `]` right after,
# `[!` / `[^` negation, escapes inside `[...]`, `{` without its `}`, nested and empty alternatives, each escaped byte
S_PINS = ['', '*', '**', '***', '****', '/**', '**/', '/**/', 'a/**', 'a/**/', 'a/**/b', '**/**', '/**/**', 'a**', '**a',
          'a/**b', 'a**/b', '?', '??', '[', '[]', '[]]', '[a]', '[!a]', '[^a]', '[!]', '[!]]', '[a-z]', '[\\]', '[]^]',
          '[a^b]', '[!^]', '[[]', '[a', 'a]', ']', '{', '}', '{}', '{a}', '{a,b}', '{,}', '{a,}', '{,b}', '{a,{b,c}}',
          '{a,{b,c},d}', '{{a}}', '{a', 'a}', '{a,b', '{a}{b}', 'x{a/**,b/*}y', '{**/a,b}', '{a,[b,c]}', '{[,]}',
          '.+^$()|\\{}]', 'a.b', 'a+b', '(x)', 'a|b', '\\', '$', '^', '-', '가/*.ts', E + '?', '{가,' + E + '}',
          '[가-힣]', 'src/**/*.ts', '**/node_modules/**', '*.{js,ts}', './a', '/a', 'a//b', 'a/**/**/b']
S_ALPHA = ['*', '*', '**', '?', '[', ']', '!', '^', '{', '}', '{', '}', ',', ',', '/', '/', '.', 'a', 'b', '+', '$', '(',
           ')', '|', '\\', '-', '가', E]
R_PINS = ['', '/', './', '.', '..', '//', './/', './/', '///', 'a', 'a/', 'a//', '/a', './a', './a/', './/a', '/a/',
          '**', '**/', '**/a', '/**/a', './**/a', '**a', '*/a', 'a/**', 'src', 'src/*.ts', './src/**', '/**', '*',
          '.a', '../a', '.\\a', '**/**', '{a,b}/', './{a,b}', '[ab]/', E + '/']
R_ALPHA = S_ALPHA + ['./', '/', '/', '**/']
# splitLines: CRLF, lone CR (stays in the line), CR CR LF, LF at the start / end, empty text
N_PINS = ['', '\n', '\r', '\r\n', '\n\n', '\r\n\r\n', '\r\r\n', '\n\r', 'a', 'a\n', '\na', 'a\r\nb', 'a\rb', 'a\nb\r\nc\n',
          '\r\n\n\r', '가\r\n' + E, 'x\r', '\r\rx\n']
N_ALPHA = ['\n', '\r', '\r\n', 'a', 'b', ' ', '가', E]
# replaceMatcher(query, false, cs): every byte of the escape set, the bytes outside it (`-`, `/`, `,`, `]` is in it)
Q_PINS = ['', '.*+?^${}()|[]\\', 'a.b', '-', '/', ',', '#', '<>', '!', '=', ':', '가', E, 'a\\b', '[a]', '$1', '\n', '\t',
          "'", '"', '`', '&']
Q_ALPHA = list('.*+?^${}()|[]\\-/,#<>!=:aZ09 ') + ['가', E, '\n']
# clipLine: line length 299/300/301 units, end at 300/301, start - 60 below 0 and past length - 300, negative start,
# pairs around the cut (KD-3 at either end)
C_LEN_ALPHA = ['a', 'b', ' ', '가', 'é', E, '\U0010ffff']
# checkName: each rejected form, near misses, `.git` in each case (KD-2 judge `.GİT`), the 255-unit bound in ASCII,
# 2/3/4-byte chars
K_PINS = ['', '.', '..', '...', '. ', ' .', '.git', '.GIT', '.Git', '.gIt', '.giT', '.GİT', '.gi̇t', '.gıt', '.ǧit', 'git',
          '.git ', '.gitx', '..git', '\x00', 'a\x00', '\\', 'a\\b', '/', 'a/b', 'x' * 255, 'x' * 256, '가' * 255,
          '가' * 256, E * 127, E * 128, 'a' + E * 127, '\U0010ffff' * 128, 'é' * 255, 'é' * 256, '.GIT\x00', 'a.git',
          '.git.', 'G', 'İ', 'K']
K_ALPHA = ['.', '.', 'g', 'G', 'i', 'I', 't', 'T', 'İ', 'ı', 'a', '\x00', '\\', '가', E, ' ']
W_PINS = ['', '/', '//', 'a', 'a/', 'a//', 'a//b', '/a', 'a/b/c', 'a/./b', 'a/../b', '.', '..', './a', 'a/.git/b',
          'a/.GIT', '.git/x', 'a\\b/c', 'a/b\x00', 'x' * 4096, 'x' * 4097, 'x' * 4096 + '/', 'x' * 4096 + '//',
          '/'.join(['x' * 255] * 16), '/'.join(['x' * 255] * 16) + '/x', 'a/' + 'x' * 256, '가' * 4096, '가' * 4097,
          E * 2048, E * 2049, 'a/' + E * 128, 'a/' + E * 127, 'a/b/', 'a/b//', '가/나', 'a /b']
W_ALPHA = ['/', '/', 'a', 'b', '.', '..', '.git', '\\', '\x00', '가', E]
# expandReplacement: every token, `$` at the end, `$<` without `>`, one and two digits against the group count (1,
# 9, 10, 12 groups), a group that did not take part, named groups present / absent / unmatched / an unknown name, the
# `` $` `` / `$'` cuts at non-ASCII positions
E_REP_ALPHA = ['$', '$$', '$&', '$`', "$'", '$0', '$1', '$2', '$9', '$00', '$01', '$09', '$10', '$11', '$12', '$13',
               '$99', '$1a', '$<', '$<a>', '$<b>', '$<>', '$<ab', '$<x>', '$<constructor>', '>', '<', 'a', '가', E,
               '1', '$$1', '$$<a>']


def e_case(rep, line, a, b, groups, has, has_named, names, named, named_has):
    matched = line[a:b]
    return {'p': 'E', 'rep': one(rep), 'matched': one(matched), 'line': one(line), 'uindex': units(line[:a]),
            'bindex': len(line[:a].encode('utf-8')), 'groups': [hx(x) for x in groups], 'has': has,
            'hasNamed': has_named, 'names': [hx(x) for x in names], 'named': [hx(x) for x in named],
            'namedHas': named_has}


def e_pins():
    out = []
    line = 'ab가' + E + 'cd'
    reps = ['', '$', 'x$', '$$', '$&', '$`', "$'", '$0', '$1', '$2', '$3', '$9', '$10', '$11', '$12', '$13', '$01',
            '$00', '$09', '$1x', '$123', '$<', '$<a', '$<a>', '$<b>', '$<c>', '$<>', '$<a>>', '$<<a>', '$$1', '$$$',
            '$&$&', 'a$`b$\'c', '$<constructor>', '$<__proto__>', '$a', '$-', '가$1' + E]
    for k in (0, 1, 9, 10, 12):
        groups = [f'g{j}' for j in range(1, k + 1)]
        has = [j % 4 != 2 for j in range(1, k + 1)]
        for rep in reps:
            for hn in (False, True):
                out.append(e_case(rep, line, 2, 4, groups, has, hn, ['a', 'b', ''] if hn else [],
                                  ['A', '', 'E'] if hn else [], [True, False, True] if hn else []))
    for a, b in ((0, 0), (0, 1), (0, len(line)), (len(line), len(line)), (3, 3), (3, 4), (4, 6)):
        out.append(e_case("$`|$&|$'", line, a, b, ['x'], [True], False, [], [], []))
    return out


def r_expand(r):
    line = r_text(r, ['a', 'b', ' ', '가', E, '$'], 0, 10)
    a = r.randint(0, len(line))
    b = r.randint(a, len(line))
    k = r.choice([0, 1, 2, 3, 9, 10, 11, 12, 20])
    groups = [r_text(r, ['x', 'y', '가', E, '$1'], 0, 3) for _ in range(k)]
    has = [r.random() < 0.8 for _ in range(k)]
    hn = r.random() < 0.5
    names, named, named_has = [], [], []
    if hn:
        for nm in r.sample(['a', 'b', 'ab', '', 'x', 'constructor', '가'], r.randint(0, 4)):
            names.append(nm)
            named.append(r_text(r, ['N', 'm', E], 0, 3))
            named_has.append(r.random() < 0.8)
    rep = r_text(r, E_REP_ALPHA, 0, 10)
    return e_case(rep, line, a, b, groups, has, hn, names, named, named_has)


def c_case(chunks, start, end):
    return {'p': 'C', 'line': recipe(chunks), 'start': start, 'end': end}


def c_pins():
    out = []
    for chunks in ([('a', 299)], [('a', 300)], [('a', 301)], [('a', 1000)], [('a', 298), (E, 1)], [('a', 299), (E, 1)],
                   [(E, 150)], [(E, 151)], [('가', 301)], [('a', 1), (E, 400)], [(E, 400)], [('é', 700)]):
        n = sum(units(p) * k for p, k in chunks)
        for start, end in ((0, 0), (0, 300), (0, 301), (59, 301), (60, 301), (61, 301), (361, 400), (n - 240, n),
                           (n - 241, n), (n - 239, n), (n, n), (n + 50, n + 60), (-5, 301), (500, 300), (100, 200)):
            out.append(c_case(chunks, start, end))
    return out


def r_clip(r):
    target = r.choice([r.randint(280, 320), r.randint(300, 900), r.randint(0, 2000)])
    chunks, n = [], 0
    while n < target:
        p = r.choice(C_LEN_ALPHA)
        k = r.randint(1, r.choice([1, 5, 100]))
        chunks.append((p, k))
        n += units(p) * k
    start = r.choice([r.randint(-10, n + 10), r.randint(0, 400), n - 300 + 60 + r.randint(-3, 3)])
    end = r.choice([start + r.randint(0, 20), r.randint(295, 305), r.randint(-5, n + 5)])
    return c_case(chunks, start, end)


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'T'}]
    cases += [{'p': 'L', 'text': one(s)} for s in L_PINS]
    cases += [{'p': 'S', 'text': one(s)} for s in S_PINS]
    cases += [{'p': 'R', 'text': one(s)} for s in R_PINS + S_PINS]
    cases += [{'p': 'N', 'text': one(s)} for s in N_PINS]
    cases += [{'p': q, 'text': one(s), 'cs': cs} for s in Q_PINS for q, cs in (('Q', 0), ('Q', 1))]
    cases += e_pins()
    cases += c_pins()
    cases += [{'p': 'K', 'text': one(s)} for s in K_PINS]
    cases += [{'p': 'W', 'text': one(s)} for s in W_PINS + K_PINS]
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'L', 'text': one(r_text(r, L_ALPHA))})
        elif k < 0.3:
            cases.append({'p': 'S', 'text': one(r_text(r, S_ALPHA))})
        elif k < 0.45:
            cases.append({'p': 'R', 'text': one(r_text(r, R_ALPHA))})
        elif k < 0.5:
            cases.append({'p': 'N', 'text': one(r_text(r, N_ALPHA))})
        elif k < 0.55:
            cases.append({'p': 'Q', 'text': one(r_text(r, Q_ALPHA)), 'cs': r.randint(0, 1)})
        elif k < 0.75:
            cases.append(r_expand(r))
        elif k < 0.85:
            cases.append(r_clip(r))
        elif k < 0.92:
            cases.append({'p': 'K', 'text': one(r_text(r, K_ALPHA, 0, 6))})
        else:
            cases.append({'p': 'W', 'text': one(r_text(r, W_ALPHA, 0, 8))})
    return cases


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p in 'LSRNQKW':
        t.append(cs['text'])
    elif p == 'E':
        t += [cs['rep'], cs['matched'], str(cs['bindex']), cs['line'], words([bytes.fromhex(x).decode() for x in cs['groups']]),
              ''.join('1' if h else '0' for h in cs['has']) or '-', '1' if cs['hasNamed'] else '0',
              words([bytes.fromhex(x).decode() for x in cs['names']]),
              words([bytes.fromhex(x).decode() if h else '' for x, h in zip(cs['named'], cs['namedHas'])])]
    elif p == 'C':
        t += [cs['line'], str(cs['start']), str(cs['end'])]
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


GLUE_RUST = 'fn sol_b(v: &[bool]) -> Vec<bool> { v.to_vec() }'
GLUE_LLVM = 'fn sol_b(v: &[bool]) -> sol::pruv_owned::PruvOwned<bool> { sol::pruv_owned::PruvOwned::from_slice(v) }'
OUTIMPL = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'globfind', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST)
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', *args.rustc_arg, str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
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


def kd_kind(cs, ts):
    """the KD row a case belongs to when lair.ts and spec.ts differ: L is KD-1, C KD-3; anything else is unexplained"""
    return {'L': 'KD-1', 'C': 'KD-3'}.get(cs['p'], '?')


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs, ts))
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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or '?' in kinds
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('trim_left_off', "while lo < hi && is_space(text[lo])", "while lo < hi && is_space(text[lo]) && false"),
    ('trim_right_off', "while hi > lo && is_space(text[hi - 1])", "while hi > lo && is_space(text[hi - 1]) && false"),
    ('empty_kept', "      if lo < hi {\n        out = vec_push", "      if lo <= hi {\n        out = vec_push"),
    ('depth_unbounded', "} else if text[k] == 125 && depth > 0 {", "} else if text[k] == 125 {"),
    ('space_no_tab', "return b == 32 || (b >= 9 && b <= 13);", "return b == 32 || (b >= 10 && b <= 13);"),
    ('star_class', 'out = string_push_str(move out, "[^/]*");', 'out = string_push_str(move out, "[^/]+");'),
    ('globstar_tail_no_cut', "out = string_truncate(move out, cut);", "out = string_truncate(move out, len(out));"),
    ('globstar_before', "let before: bool = i == 0 || glob[i - 1] == 47;", "let before: bool = glob[i - 1] == 47;"),
    ('class_from_i1', "let close: i64 = index_of(glob, 93, i + 2);", "let close: i64 = index_of(glob, 93, i + 1);"),
    ('class_no_caret_negate', "glob[i + 1] == 33 || glob[i + 1] == 94;", "glob[i + 1] == 33;"),
    ('class_set0', "out = push_escaped(move out, glob, lo, close, 1);", "out = push_escaped(move out, glob, lo, close, 0);"),
    ('alt_sep', "out = string_push_char(move out, 124);", "out = string_push_char(move out, 44);"),
    ('escape_no_dot', "  if c == 46 || c == 43 ||", "  if c == 43 ||"),
    ('escape_star_all', "return set == 2 && (c == 42", "return set >= 0 && (c == 42"),
    ('body_dot_only', "if len(pattern) >= 2 && pattern[0] == 46 && pattern[1] == 47 {", "if len(pattern) >= 2 && pattern[0] == 46 {"),
    ('rooted_prefix', "if lo == 0 && !(hi - lo >= 3", "if !(hi - lo >= 3"),
    ('crlf_kept', "      if k > start && text[k - 1] == 13 {\n        end = k - 1;", "      if k > start && text[k - 1] == 12 {\n        end = k - 1;"),
    ('sep_crlf', 'seps = vec_push::<String>(move seps, string_from("\\r\\n"));', 'seps = vec_push::<String>(move seps, string_from("\\n"));'),
    ('dollar_dollar', "out = string_push_char(move out, 36);\n      k = k + 2;", "out = string_push_char(move out, 38);\n      k = k + 2;"),
    ('prefix_whole', "out = string_push_str(move out, subview(line, 0, index));", "out = string_push_str(move out, line);"),
    ('two_digit_upper', "if end - k == 3 && two >= 1 && two < count {", "if end - k == 3 && two >= 1 && two <= count {"),
    ('one_digit_zero', "} else if one >= 1 && one < count {", "} else if one >= 0 && one < count {"),
    ('named_no_groups', "out = string_push_str(move out, subview(replacement, k, close + 1));", "out = string_push_str(move out, subview(replacement, k + 1, close + 1));"),
    ('group_has_ignored', "if has && len(buf) + len(text) <= EXPAND_GROUP_OUT {", "if len(buf) + len(text) <= EXPAND_GROUP_OUT {"),
    ('clip_minus_60', "let mut offset: i64 = start - 60;", "let mut offset: i64 = start - 59;"),
    ('clip_end_gate', "if end <= line_text() {\n    return 0;", "if end < line_text() {\n    return 0;"),
    ('unit_pair_one', "      if c >= 240 {\n        w = 2;", "      if c >= 250 {\n        w = 2;"),
    ('unit_len_pair', "      if c >= 240 {\n        units = units + 1;", "      if c >= 250 {\n        units = units + 1;"),
    ('name_git_case', "lower(name[1]) == 103", "name[1] == 103"),
    ('name_255', "return unit_len(name) <= 255;", "return unit_len(name) <= 256;"),
    ('name_backslash', "    if name[k] == 0 || name[k] == 92 {", "    if name[k] == 0 {"),
    ('path_4096', "unit_len(subview(path, 0, hi)) > 4096", "unit_len(subview(path, 0, hi)) > 4097"),
    ('name_is_prefix', "return len(name) == hi - lo && eq_range(", "return len(name) <= hi - lo && eq_range("),
    ('rel_end_keep', "  while hi > 0 && path[hi - 1] == 47", "  while hi > 1 && path[hi - 1] == 47"),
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
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per call)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_call']}/{h['allocs_per_call']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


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
