"""LMAP-AV runner: generated cases (boundaries + random) judged by Node on the Lair source at b90b6c53, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-big]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'b90b6c53'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='1048576:4096:50,67108864:65536:10000',
                help='perf cells <stream bytes>:<chunk bytes>:<denied entries> (M, L)')
ap.add_argument('--no-big', action='store_true', help='leave out the 16 MiB MAX_LINE boundary cases (mutant runs keep them)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/agylines.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# agy-stream.ts 15-16 (MAX_LINE), 35-40 (AGY_TOOL_KIND, agyActivityKind), 126-147 (createAgyParser), 149-164
# (deniedName, deniedNote); wire-extra.ts 47-52 (ko) and 182-187 (en), the wireExtra.agy denied texts.
STREAM = 'src/backend/agy-stream.ts'
EXTRA = 'src/shared/i18n/wire-extra.ts'
MAXLINE = (STREAM, r'''/** 줄 크기 한도(claude-cli.ts·grok 쪽과 같다). 줄바꿈 없이 이보다 길어지면 실패로 끝낸다. */
const MAX_LINE = 16 * 1024 * 1024;''')
KIND = (STREAM, r'''/**
 * agy 도구 이름 → 작업자 활동 종류 표(묶음 2 E12). 근거: 문서에 적힌 이름만 넣었다(docs/notes/agy-engine-2026-10-05.md 115행: 출력 표본의 view_file,
 * 136행: agy 1.2.7 부터 기본 도구에서 빠진 list_dir). 나머지 이름(명령·쓰기·웹 도구)은 실측하지 못해 표에 없고 other 로 간다.
 */
const AGY_TOOL_KIND: Record<string, WorkerActivityKind> = { view_file: 'read', list_dir: 'list' };
export function agyActivityKind(name: string): WorkerActivityKind { return AGY_TOOL_KIND[name] ?? 'other'; }''')
PARSER = (STREAM, r'''/** 줄 단위 해석기. 조각을 넣으면 완성된 줄마다 onEvent 를 부른다. 줄이 한도를 넘으면 overflow 가 참이 된다. */
export function createAgyParser(onEvent: (event: AgyEvent) => void): { push(chunk: string): void; end(): void; readonly overflow: boolean } {
  let buffer = '';
  let overflow = false;
  const handle = (raw: string) => {
    const line = raw.trim();
    if (!line) return;
    const event = parseAgyLine(line);
    if (event) onEvent(event);
  };
  return {
    push(chunk) {
      if (overflow) return;
      buffer += chunk;
      let index: number;
      while ((index = buffer.indexOf('\n')) >= 0) { const line = buffer.slice(0, index); buffer = buffer.slice(index + 1); handle(line); }
      if (buffer.length > MAX_LINE) { overflow = true; buffer = ''; }
    },
    end() { if (!overflow) handle(buffer); buffer = ''; },
    get overflow() { return overflow; },
  };
}''')
DENIED = (STREAM, r'''/** 거절된 동작 이름을 사람 말로. 모르는 동작은 agy 가 알린 이름을 그대로 쓴다. */
function deniedName(item: AgyDenied, language: UiLanguage): string {
  const key = `${item.action} ${item.displayName}`.toLowerCase();
  if (/write|edit|create|replace/.test(key)) return wireLocal(wire('wireExtra.agy.denied.write'), '파일 쓰기', language);
  if (/command|shell|bash|terminal/.test(key)) return wireLocal(wire('wireExtra.agy.denied.command'), '명령 실행', language);
  if (/read_url|fetch|browse/.test(key)) return wireLocal(wire('wireExtra.agy.denied.url'), '주소 읽기', language);
  if (/read|view|list|grep|search/.test(key)) return wireLocal(wire('wireExtra.agy.denied.read'), '파일 읽기', language);
  if (/mcp/.test(key)) return wireLocal(wire('wireExtra.agy.denied.mcp'), 'MCP 도구', language);
  return (item.displayName || item.action).slice(0, 60);
}

/** 답 끝에 붙일 거절 목록 줄. 없으면 빈 글(R6: denied_actions 를 성공으로 단정하지 않는다). 답 끝에 굳는 글이라 언어는 부르는 쪽이 그 실행의 답 언어(instructionLanguage)로 넘긴다. */
export function deniedNote(denied: AgyDenied[], language: UiLanguage): string {
  const names = [...new Set(denied.map(item => deniedName(item, language)).filter(Boolean))];
  return names.length ? wireLocal(wire('wireExtra.agy.deniedNote', { names: names.join(', ') }), `agy 가 허용받지 못한 동작: ${names.join(', ')}`, language) : '';
}''')
KO = (EXTRA, r'''  'wireExtra.agy.denied.write': '파일 쓰기',
  'wireExtra.agy.denied.command': '명령 실행',
  'wireExtra.agy.denied.url': '주소 읽기',
  'wireExtra.agy.denied.read': '파일 읽기',
  'wireExtra.agy.denied.mcp': 'MCP 도구',
  'wireExtra.agy.deniedNote': 'agy 가 허용받지 못한 동작: {names}',''')
EN = (EXTRA, r'''  'wireExtra.agy.denied.write': 'file write',
  'wireExtra.agy.denied.command': 'command run',
  'wireExtra.agy.denied.url': 'URL read',
  'wireExtra.agy.denied.read': 'file read',
  'wireExtra.agy.denied.mcp': 'MCP tool',
  'wireExtra.agy.deniedNote': 'Actions agy was not allowed to take: {names}',''')
PIECES = [MAXLINE, KIND, PARSER, DENIED, KO, EN]

# The stub prelude: parseAgyLine hands the trimmed line back (its parsing is not ported); wire / wireLocal render the
# copied tables as src/shared/i18n/wire.ts 31-34 and 163-186 do (en table for 'en', else ko; `{name}` from the args).
PRELUDE = r'''const parseAgyLine = (line: string) => ({ kind: 'line', line });
function wire(key: string, params?: Record<string, string>) { return params && Object.keys(params).length ? { key, args: { ...params } } : { key }; }
function wireLocal(value: { key: string; args?: Record<string, string> }, fallback: string, language: string): string {
  const table = language === 'en' ? EN : KO;
  const template = Object.prototype.hasOwnProperty.call(table, value.key) ? table[value.key] : KO[value.key];
  if (typeof template !== 'string') return fallback;
  const params = value.args ?? {};
  let complete = true;
  const text = template.replace(/\{([^{}]+)\}/g, (_whole, name) => {
    if (!Object.prototype.hasOwnProperty.call(params, name)) { complete = false; return ''; }
    return String(params[name]);
  });
  return complete ? text : fallback;
}'''
EXPORTS = 'export { MAX_LINE, deniedName };'
# The probe (lair.ts and spec.ts): the judge reads the buffer a push leaves next to `overflow`.
PROBE = ('    get overflow() { return overflow; },', '    get buffer() { return buffer; },\n    get overflow() { return overflow; },')
# spec.ts: the port's rules (README KD-1..KD-4).
SPEC_EDITS = [
    ('KD-1', '    const line = raw.trim();', "    const line = raw.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');"),
    ('KD-2', '`${item.action} ${item.displayName}`.toLowerCase();', '`${item.action} ${item.displayName}`.replace(/[A-Z]+/g, w => w.toLowerCase());'),
    ('KD-3', "return AGY_TOOL_KIND[name] ?? 'other';", "return Object.hasOwn(AGY_TOOL_KIND, name) ? AGY_TOOL_KIND[name] : 'other';"),
    ('KD-4', 'return (item.displayName || item.action).slice(0, 60);',
     'return (s => { let e = Math.min(60, s.length); if (e < s.length && /[\\uD800-\\uDBFF]/.test(s[e - 1])) e--; return s.slice(0, e); })(item.displayName || item.action);'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT + probe + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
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
    s = '\n\n'.join([f'const KO: Record<string, string> = {{\n{KO[1]}\n}};', f'const EN: Record<string, string> = {{\n{EN[1]}\n}};',
                     PRELUDE, MAXLINE[1], KIND[1], PARSER[1], DENIED[1], EXPORTS]) + '\n'
    assert s.count(PROBE[0]) == 1
    s = s.replace(*PROBE)
    (dst / 'lair.ts').write_text(s)
    for _, old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) runs -> `<hex>*<count>` joined by `+` (harness.rs text_of), `-` if empty"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return '+'.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def hex_list(items):
    return ','.join('k' + hx(x) for x in items) if items else '-'


M = 16 * 1024 * 1024
E = '😀'
# white space: the ASCII set the port trims (KD-1), and JS-only trim chars (NBSP, U+2028/9, BOM, U+3000, U+1680, U+FEFF)
JS_SPACE = [' ', ' ', ' ', '﻿', '　', ' ', ' ', ' ']
S_PINS = [
    [], [''], ['a'], ['a\n'], ['\n'], ['\n\n\n'], ['a\nb'], ['a', 'b\n', 'c'], ['a', 'b', 'c'], ['  x  \n'], ['\r\n'],
    ['x\r\n'], ['\t\v\f\r \n'], ['\t\v\f\r '], [' a b \n c d '], ['a\n', '', '\nb'], ['{"event":"init"}\n{"x":1}\n'],
    ['가나\n다', '라\n'], [E + '\n' + E], [E, E, '\n'], ['\n', ' '], ['x\n', '   '], ['x\n', '   y'],
] + [[f'{sp}x{sp}\n'] for sp in JS_SPACE] + [[f'{sp}\n'] for sp in JS_SPACE] + [['x' + sp] for sp in JS_SPACE] + [
    ['\u0085x\u0085\n'], ['​x​\n'], [' \t x 　\n'], ['x\u000b\u000c\n'],
]
# MAX_LINE: (runs per chunk); units vs UTF-8 bytes: 'a' 1/1, '가' 1/3, E 2/4
BIG = [
    [[('a', M)]], [[('a', M + 1)]], [[('a', M - 1)], [('a', 1)]], [[('a', M - 1)], [('a', 2)]],
    [[('a', M)], [('\n', 1)]], [[('a', M + 1), ('\n', 1)]], [[('a', M + 5), ('\n', 1), ('b', 3)]],
    [[('a', M + 1)], [('b\n', 1)], [('c\n', 1)]], [[('가', M)]], [[('가', M + 1)]], [[(E, M // 2)]],
    [[(E, M // 2), ('a', 1)]], [[('a', M - 1), (E, 1)]], [[('a', 10_000_000)], [('a', 6_777_216)], [('a', 1)]],
    [[('x\n', 1), ('a', M)], [('\n', 1), ('y', M + 1)], [('z\n', 1)]], [[(' ', M), ('a', 1)]],
]


def s_case(chunks):
    return {'p': 'S', 'chunks': [recipe([(ch, 1)]) for ch in chunks]}


def r_chunks(r):
    alpha = ['a', 'b', 'xyz', ' ', '\n', '\n', '\r', '\t', '\r\n', '\n\n', ' ', '가', E, ' ', '　', '{"x":1}',
             '﻿', '\v']
    out = []
    for _ in range(r.randint(0, 8)):
        out.append(''.join(r.choice(alpha) for _ in range(r.choice([0, 1, 2, 5, 20, r.randint(0, 80)]))))
    return out


K_PINS = ['view_file', 'list_dir', '', 'View_file', 'VIEW_FILE', 'view_file ', ' view_file', 'view_fil', 'xview_file',
          'list_dir\n', 'list_dirs', 'constructor', 'toString', '__proto__', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
          'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupSetter__', 'run_command',
          'read_url_content', 'write_to_file', 'grep_search', 'other', 'read', 'list', '한글', E, 'view_file\x00']

# deniedName actions / display names: every pattern word in mixed case, the precedence of the regex chain, the word split
# by the joining space, the non-ASCII case folds (KD-2: U+0130, U+212A) and the 60-unit cut (KD-4).
WORDS = ['write', 'edit', 'create', 'replace', 'command', 'shell', 'bash', 'terminal', 'read_url', 'fetch', 'browse',
         'read', 'view', 'list', 'grep', 'search', 'mcp']
ACTIONS = ['', 'write_to_file', 'run_command', 'read_url_content', 'view_file', 'mcp_tool', 'unknown_tool', 'READ', 'Edit',
           'BaSh', 'rea', 'wri', 'read_ur', 'url', 'mc', 'MCP', 'delete_path', 'x' * 61, 'Codebase', 'deploy', 'VİEW',
           'LİST', 'li̇st', 'KILL', 'Kill', 'ſearch', 'ﬆ', 'edit_read', 'mcp_read', 'fetch_list']
DISPLAYS = ['', 'Write File', 'te', 'd', 'l', 'Run Command', 'Open URL', 'p', 'Unknown', 'Deploy app', '파일 지우기',
            'a' * 59, 'a' * 60, 'a' * 61, 'a' * 59 + E, 'a' * 58 + E, 'a' * 60 + E, E * 30, E * 31, E * 29 + 'a' + E,
            '가' * 60, '가' * 61, '가' * 59 + E, '{names}', '$&, x', 'a, b', 'TERMINAL', 'Search Web', '﻿x', 'ver']


def d_cases(r):
    out = []
    for a in ACTIONS:
        for d in DISPLAYS:
            out.append({'p': 'D', 'lang': r.randint(0, 1), 'action': hx(a) or '-', 'display': hx(d) or '-'})
    for w in WORDS:
        for form in (w, w.upper(), w.capitalize(), 'x' + w + 'y'):
            for lang in (0, 1):
                out.append({'p': 'D', 'lang': lang, 'action': hx(form), 'display': '-'})
                out.append({'p': 'D', 'lang': lang, 'action': '-', 'display': hx(form)})
    for w in WORDS:        # every word split across the space never matches
        for k in range(1, len(w)):
            out.append({'p': 'D', 'lang': 1, 'action': hx(w[:k]), 'display': hx(w[k:])})
    return out


def r_name(r):
    pool = ACTIONS + DISPLAYS + WORDS
    if r.random() < 0.6:
        return r.choice(pool)
    alpha = ['a', 'Z', '_', ' ', '가', E, 'e', 'd', 'i', 't', 'r', 'MCP', 'View', 'İ', 'K', ',']
    return ''.join(r.choice(alpha) for _ in range(r.choice([0, 1, 3, 10, 30, 59, 60, 61, 70])))


def n_case(lang, items):
    return {'p': 'N', 'lang': lang, 'acts': hex_list([a for a, _ in items]), 'names': hex_list([d for _, d in items])}


N_PINS = [
    [], [('', '')], [('', ''), ('', '')], [('write_to_file', '')], [('write_to_file', ''), ('replace', 'Edit')],
    [('run_command', ''), ('write_to_file', ''), ('run_command', 'x')], [('deploy', ''), ('deploy', ''), ('Deploy', '')],
    [('a', 'b'), ('c', 'b'), ('b', '')], [('', '{names}'), ('x', '$&')], [('x', 'a, b'), ('y', 'a'), ('z', 'b')],
    [('x', 'a' * 61), ('y', 'a' * 60)], [('x', 'a' * 59 + E), ('y', 'a' * 59)], [('mcp', ''), ('MCP', ''), ('', 'mcp')],
    [(w, '') for w in WORDS], [('', w) for w in reversed(WORDS)], [('u', f'T{k % 7}') for k in range(60)],
]


def gen_cases(big):
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [s_case(ch) for ch in S_PINS]
    if big:
        cases += [{'p': 'S', 'chunks': [recipe(runs) for runs in chunks]} for chunks in BIG]
    cases += [{'p': 'K', 'name': hx(n) or '-'} for n in K_PINS]
    cases += d_cases(r)
    cases += [n_case(lang, items) for items in N_PINS for lang in (0, 1)]
    for _ in range(args.random):
        k = r.random()
        if k < 0.4:
            cases.append(s_case(r_chunks(r)))
        elif k < 0.5:
            cases.append({'p': 'K', 'name': hx(r_name(r)) or '-'})
        elif k < 0.8:
            cases.append({'p': 'D', 'lang': r.randint(0, 1), 'action': hx(r_name(r)) or '-', 'display': hx(r_name(r)) or '-'})
        else:
            n = r.choice([0, 1, 2, 3, 5, 10, 50, r.randint(0, 120)])
            items = [(r_name(r), r_name(r) if r.random() < 0.7 else '') for _ in range(n)]
            if items and r.random() < 0.5:
                items += [r.choice(items) for _ in range(r.randint(1, 5))]
            cases.append(n_case(r.randint(0, 1), items))
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'S':
        return ' '.join(['S'] + cs['chunks'])
    if p == 'K':
        return f"K {cs['name']}"
    if p == 'D':
        return f"D {cs['lang']} {cs['action']} {cs['display']}"
    return f"N {cs['lang']} {cs['acts']} {cs['names']}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'agylines', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases(big):
    cases = gen_cases(big)
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_kind(cs, ts, want):
    """the KD row a case belongs to when lair.ts and spec.ts differ"""
    if cs['p'] == 'S':
        return 'KD-1'
    if cs['p'] == 'K':
        return 'KD-3'
    if 'efbfbd' in ts and 'efbfbd' not in want:   # a lone high surrogate kept by slice(0, 60)
        return 'KD-4'
    return 'KD-2'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs, ts, want))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def short(cs):
    return {k: (v[:120] + '...' if isinstance(v, str) and len(v) > 120 else v) for k, v in cs.items()}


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
              f'KD judged by spec: {len(kd)} {kinds}', flush=True)
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(short(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('max_line', 'return 16 * 1024 * 1024;', 'return 16 * 1024 * 1024 - 1;'),
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('trim_end', 'while i > lo && is_space(s[i - 1])', 'while i > lo && s[i - 1] == 32'),
    ('push_empty', '  if hi > lo && is_char_boundary(raw, lo)', '  if hi >= lo && is_char_boundary(raw, lo)'),
    ('utf16_astral', 'if c >= 240 {\n      units = units + 2;', 'if c >= 240 {\n      units = units + 1;'),
    ('utf16_cont', '} else if c < 128 || c >= 192 {\n      units = units + 1;', '} else {\n      units = units + 1;'),
    ('overflow_keep', '    return AgyPush { lines: vec_new::<String>(), rest: string_from(buffer), overflow: true };',
     '    return AgyPush { lines: vec_new::<String>(), rest: string_from(buffer), overflow: false };'),
    ('no_buffer', '    rest = string_push_str(move rest, buffer);\n', ''),
    ('head_buffer', '    head = string_push_str(move head, buffer);\n', ''),
    ('next_start', '      start = k + 1;', '      start = k;'),
    ('overflow_gt', 'if len(rest) > max_line() && utf16_len(rest) > max_line() {',
     'if len(rest) > max_line() && utf16_len(rest) >= max_line() {'),
    ('overflow_bytes', 'if len(rest) > max_line() && utf16_len(rest) > max_line() {', 'if len(rest) > max_line() {'),
    ('overflow_rest', '    return AgyPush { lines: move lines, rest: string_new(), overflow: true };',
     '    return AgyPush { lines: move lines, rest: move rest, overflow: true };'),
    ('end_overflow', '  if overflow {\n    return None;', '  if !overflow && overflow {\n    return None;'),
    ('kind_list', '  if string_eq(name, "list_dir") {\n    return Some(2);', '  if string_eq(name, "list_dir") {\n    return Some(1);'),
    ('kind_other', '    None => {\n      return 6;', '    None => {\n      return 5;'),
    ('lower', 'if b >= 65 && b <= 90 {\n    return b + 32;', 'if b >= 65 && b < 90 {\n    return b + 32;'),
    ('has_last', 'while i + len(w) <= len(s)', 'while i + len(w) < len(s)'),
    ('key_display', 'return has_word(action, w) || has_word(display, w);', 'return has_word(action, w);'),
    ('chain_url', 'if key_has(action, display, "read_url") || key_has(action, display, "fetch")',
     'if key_has(action, display, "read_ur") || key_has(action, display, "fetch")'),
    ('chain_order', '     || key_has(action, display, "replace") {\n    return 0;', '     || key_has(action, display, "replace") {\n    return 1;'),
    ('label_en', '  if lang == 1 {\n    if kind == 0 {', '  if lang == 0 {\n    if kind == 0 {'),
    ('label_mcp', 'return string_from("MCP tool");', 'return string_from("MCP tools");'),
    ('cut_pair', '    let mut u: i64 = 2;', '    let mut u: i64 = 1;'),
    ('cut_width', '      w = 3;', '      w = 2;'),
    ('cut_60', 'return cut_units(display, 60);', 'return cut_units(display, 61);'),
    ('name_display', '  if len(display) > 0 {\n    return cut_units(display, 60);', '  if len(action) > 0 {\n    return cut_units(display, 60);'),
    ('dedupe', 'if len(n) > 0 && !listed(seen, n) {', 'if len(n) > 0 {'),
    ('drop_empty', 'if len(n) > 0 && !listed(seen, n) {', 'if !listed(seen, n) {'),
    ('sep', 'string_push_str(move out, ", ");', 'string_push_str(move out, ",");'),
    ('note_first', '      if len(seen) > 0 {', '      if k > 0 {'),
    ('note_ko', 'out = string_push_str(move out, "agy 가 허용받지 못한 동작: ");', 'out = string_push_str(move out, "agy 가 허용받지 못한 동작:");'),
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
            nbytes, chunk, entries = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), nbytes, chunk, entries], capture_output=True, text=True,
                               timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<5} {n:<18} pruv {j['median_ns']:>13} hand {h['median_ns']:>13} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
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
    cases, expect = judged_cases(not args.no_big)
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
