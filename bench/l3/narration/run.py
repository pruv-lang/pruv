"""LMAP-AA runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (the progress field is a bare Vec<String> result: LG-27 is rs/rust only, so that
entry waits on rs/llvm, asserted as the exact codegen/unsupported_type error, and the file above the ENTRIES line is
compiled there); mutants of root.pruv; a structure check; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
SRC = 'src/logic/narration.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/narration.rs'
MARK = '// ---------------------------------------------------------------- ENTRIES'
# rs/llvm: an entry with Vec<String> in its signature has no C ABI (LG-27 is rs/rust only).
LLVM_WAIT = ('unsupported_type',
             'host entry crate::split_progress_progress has owned collections in its signature, which have no C ABI')

# The exact source lines judged: src/logic/narration.ts lines 6..126 at 657ef63e (`const MARK` to the end of
# stripMarkers), asserted as one run occurring once. Lines 1..5 (comments, the type import of ../shared/contracts and
# the unused reply-blocks import) and narrationOn / the Activity and Turn folds after line 126 are not loaded.
NARRATION_LINES = [
    "const MARK = '› ';",
    '// 최상위 줄이 아닌 것: 들여쓴 줄, 인용, 목록, 표. 이 줄들은 표지로 해석하지 않는다.',
    '// 최상위 줄은 첫 글자가 공백·탭이 아닌 줄뿐이다.',
    'const INDENTED = /^[ \\t]/;',
    'const QUOTE = /^>/;',
    'const LIST = /^(?:[-*+]|\\d{1,9}[.)]) /;',
    'const TABLE = /^\\|/;',
    'const SEPARATOR_CELL = /^\\s*:?-{3,}:?\\s*$/;',
    '',
    '/** 표 구분 줄: "|" 로 나뉜 칸마다 - 3개 이상과 선택 콜론. */',
    'function isSeparator(line: string): boolean {',
    "  if (!line.includes('|')) return false;",
    "  const cells = line.trim().replace(/^\\|/, '').replace(/\\|$/, '').split('|');",
    '  return cells.every(cell => SEPARATOR_CELL.test(cell));',
    '}',
    'const FENCE = /^ {0,3}(`{3,}|~{3,})(.*)$/;',
    '// 문장 끝 바로 뒤의 " › "는 새 진행 줄의 시작이다. 옛 브라우저를 위해 뒤돌아보기 없이 끝 글자까지 잡아 앞 조각에 되붙인다.',
    'const INLINE = /[.!?。…] › /g;',
    '',
    'function splitInline(text: string): string[] {',
    '  const pieces: string[] = [];',
    '  let from = 0;',
    '  INLINE.lastIndex = 0;',
    '  for (let found = INLINE.exec(text); found; found = INLINE.exec(text)) {',
    '    pieces.push(text.slice(from, found.index + 1));',
    '    from = found.index + found[0].length;',
    '  }',
    '  pieces.push(text.slice(from));',
    '  return pieces;',
    '}',
    '',
    "type Item = { kind: 'body'; line: string; fenced: boolean } | { kind: 'progress'; text: string } | { kind: 'hidden' };",
    '',
    '/** 줄 단위로 표지·본문을 가른다. 펜스는 같은 문자·같거나 긴 길이로만 닫힌다(3번). */',
    'function scan(text: string, streaming: boolean): Item[] {',
    "  const lines = text.split('\\n');",
    '  const items: Item[] = [];',
    "  let fence = '';",
    '  let inTable = false;',
    '  lines.forEach((line, at) => {',
    '    if (fence) {',
    '      const close = FENCE.exec(line);',
    "      if (close && close[1][0] === fence[0] && close[1].length >= fence.length && !close[2].trim()) fence = '';",
    "      items.push({ kind: 'body', line, fenced: true });",
    '      return;',
    '    }',
    '    const open = FENCE.exec(line);',
    '    if (open) {',
    '      fence = open[1];',
    '      inTable = false;',
    "      items.push({ kind: 'body', line, fenced: true });",
    '      return;',
    '    }',
    '    // 표 상태는 "|" 가 든 줄이 이어질 때만 유지한다. 빈 줄·공백뿐인 줄·"|" 없는 줄은 들여쓰기와 상관없이 바로 푼다.',
    "    if (!line.includes('|')) inTable = false;",
    "    else if (!INDENTED.test(line) && (isSeparator(line) || isSeparator(lines[at + 1] ?? '') || inTable)) {",
    '      inTable = true;',
    "      items.push({ kind: 'body', line, fenced: false });",
    '      return;',
    '    }',
    '    if (INDENTED.test(line) || QUOTE.test(line) || LIST.test(line) || TABLE.test(line)) {',
    "      items.push({ kind: 'body', line, fenced: false });",
    '      return;',
    '    }',
    "    if (streaming && at === lines.length - 1 && line === '›') {",
    "      items.push({ kind: 'hidden' });",
    '      return;',
    '    }',
    '    const marked = line.startsWith(MARK);',
    '    const pieces = splitInline(marked ? line.slice(MARK.length) : line);',
    '    pieces.forEach((piece, index) => {',
    "      if (index === 0 && !marked) items.push({ kind: 'body', line: piece, fenced: false });",
    "      else items.push({ kind: 'progress', text: piece });",
    '    });',
    '  });',
    '  return items;',
    '}',
    '',
    "const blank = (item: Item) => item.kind === 'body' && !item.fenced && !item.line.trim();",
    '',
    '/**',
    ' * 답 글에서 진행 줄을 가른다. progress 는 표지를 뗀 글, body 는 진행 줄을 뺀 글이다.',
    ' * 흐르는 중 끝줄이 "›" 한 글자뿐이면 그 줄만 잠시 감춘다(3번). endsWithProgress 는 마지막 내용 줄이 진행 줄인지다.',
    ' */',
    'export function splitProgress(text: string, streaming: boolean): { body: string; progress: string[]; endsWithProgress: boolean } {',
    '  const items = scan(text, streaming);',
    "  const progress = items.flatMap(item => item.kind === 'progress' && item.text.trim() ? [item.text] : []);",
    "  const content = items.filter(item => item.kind !== 'hidden' && !blank(item));",
    "  const endsWithProgress = content.at(-1)?.kind === 'progress';",
    '  // 진행 줄에 붙은 빈 줄은 버리고, 진행 줄을 뺀 자리 앞뒤에 본문이 다 있으면 빈 줄 하나를 남긴다. 펜스 밖 연속 빈 줄은 둘로 줄인다.',
    '  const lines: string[] = [];',
    '  let run = 0;',
    '  let gap = false;',
    '  items.forEach((item, at) => {',
    "    if (item.kind === 'progress') {",
    '      gap = true;',
    '      return;',
    '    }',
    "    if (item.kind !== 'body') return;",
    '    if (blank(item)) {',
    '      const before = items.slice(0, at).reverse().find(other => !blank(other));',
    '      const after = items.slice(at + 1).find(other => !blank(other));',
    "      if (before?.kind === 'progress' || after?.kind === 'progress') return;",
    '      if (++run > 2) return;',
    '    } else {',
    '      run = 0;',
    "      if (gap && lines.some(line => line.trim())) lines.push('');",
    '      gap = false;',
    '    }',
    '    lines.push(item.line);',
    '  });',
    '  while (lines.length && !lines[0].trim()) lines.shift();',
    '  while (lines.length && !lines.at(-1)!.trim()) lines.pop();',
    "  return { body: lines.join('\\n'), progress, endsWithProgress };",
    '}',
    '',
    '/** 진행 기록 설명 줄용: 표지 줄의 "› "만 떼고 줄은 그 자리에 둔다(쪼갠 줄은 나눈다, 설계 8번). */',
    'export function stripMarkers(text: string): string {',
    "  return scan(text, false).flatMap(item => item.kind === 'body' ? [item.line] : item.kind === 'progress' ? [item.text] : []).join('\\n');",
    '}',
    '',
]
# spec.ts: the port's rules (README KD-1): `trim()` and `\s` are ASCII 9..13 and 32.
SPEC_PRELUDE = "const T = (s: string) => s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');\n"
SPEC_EDITS = [
    ('const SEPARATOR_CELL = /^\\s*:?-{3,}:?\\s*$/;', 'const SEPARATOR_CELL = /^[\\t\\n\\v\\f\\r ]*:?-{3,}:?[\\t\\n\\v\\f\\r ]*$/;'),
    ("line.trim().replace(/^\\|/, '')", "T(line).replace(/^\\|/, '')"),
    ('!close[2].trim()', '!T(close[2])'),
    ('!item.line.trim()', '!T(item.line)'),
    ('item.text.trim() ?', 'T(item.text) ?'),
    ('lines.some(line => line.trim())', 'lines.some(line => T(line))'),
    ('!lines[0].trim()', '!T(lines[0])'),
    ('!lines.at(-1)!.trim()', '!T(lines.at(-1)!)'),
]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """narration.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec.ts: with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    n = len(NARRATION_LINES)
    hits = [i for i in range(len(lines)) if lines[i:i + n] == NARRATION_LINES]
    assert len(hits) == 1, hits
    s = '\n'.join(NARRATION_LINES) + '\n'
    assert s.count('.trim()') == 7 and s.count('\\s') == 2, 'every Unicode trim / \\s has a spec edit'
    (dst / 'narration.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    assert '.trim()' not in s and '\\s' not in s
    (dst / 'spec.ts').write_text(SPEC_PRELUDE + s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


M = '› '
UWS = [' ', '　', '﻿', ' ', ' ', ' ']   # JS trim / \s, not ASCII (KD-1)
WORDS = ['파일을 읽었다', 'Checked it', 'done', '본문', 'x', 'a b', '설정', '…', '。', '›', '>', '|']
PUNCT = ['.', '!', '?', '。', '…', ',', ':', '']
LINES = [
    '', ' ', '  ', '\t', '\v', '\f', '\r', ' \t ', M, M.strip(), M + ' ', M + 'x', '›x', ' ' + M + 'x', '\t' + M + 'x',
    M + 'a. › b', 'a. › b', 'a! › b? › c', 'a。 › b', 'a… › b', 'a, › b', 'a. ›b', 'a.  › b', 'a . › b', '. › ',
    '. › . › ', M + '. › ', 'a.› b', M + M + 'x', '> ' + M + 'q', '>' + M, '- ' + M + 'l', '* x', '+ x', '-x',
    '1. ' + M + 'x', '12) x', '123456789. x', '1234567890. x', '1.x', '0) x', '.1 x', '123456789. › x', '1234567890. › x', '12) › x',
    '```', '````', '~~~', '``', '~~', ' ```', '   ```', '    ```', '```ts', '``` ', '```\r', '```x ', '```x ',
    '~~~ x', '`~`', '```` ', '~~~~', '```' + M + 'x', '\t```',
    '| a | b |', '|---|---|', '| :-: | --: |', '|---|', '---|---', '| a |', '|-|', '|--|', ' | a |', ' |---|', 'a | b',
    '| --- | -- |', '|:---:|', '| ::--- |', '|---|\r', '||', '|', '| › x |', M + '| x |',
    ' ', '　x', M + ' ', 'a. ›  ', '|  --- |', '``` ', '```x ',
]


def rand_line(r):
    k = r.random()
    if k < 0.45:
        return r.choice(LINES)
    if k < 0.6:
        return M + r.choice(WORDS) + r.choice(PUNCT)
    if k < 0.75:
        parts = [r.choice(WORDS) + r.choice(PUNCT) for _ in range(r.randint(1, 4))]
        return r.choice(['', M]) + ' › '.join(parts)
    if k < 0.82:
        return r.choice(UWS) * r.randint(1, 2) + r.choice(['', 'x', M])
    if k < 0.9:
        return ''.join(r.choice(['|', '-', ':', ' ', 'a', '\t']) for _ in range(r.randint(1, 8)))
    return r.choice([' ', '', '`', '~']) * r.randint(0, 2) + r.choice(['`', '~']) * r.randint(2, 5) + r.choice(['', ' ', 'x', ' x ', '\t'])


def gen_texts():
    r = random.Random(args.seed)
    texts = [''] + LINES[:]
    pins = [
        M + 'a\n\nbody', 'body\n\n' + M + 'a', 'body\n' + M + 'a\nmore', 'body\n\n\n\n' + M + 'a\n\n\nmore',
        'a\n\n\n\n\nb', '\n\n\na\n\n', ' \n\t\nbody\n \n', 'a\n' + M + 'p\n\n\nb\n\n\n\nc', M + 'p', M + 'p\n', M + 'p\n\n',
        M + 'p\n›', 'body\n›', '›\nbody', 'body\n› ', 'body\n›\n', '```\n' + M + 'x\n```\n' + M + 'y',
        '```\n' + M + 'x', '````\n```\n' + M + 'x\n````\n' + M + 'y', '~~~\n```\n' + M + 'x\n~~~', '```\n \n\n\n\n```',
        '```\n```x\n' + M + 'x\n```', '```\n```  \n' + M + 'x', '```\n```  \n' + M + 'x',
        '| a | b |\n|---|---|\n' + M + 'x | y', '| a | b |\n|---|---|\n' + M + 'x\n' + M + 'y',
        M + 'x | y\n|---|---|', 'a | b\n|---|', '  a | b\n|---|\n' + M + 'c',
        'a. › b\n\n\nc', M + 'a. › b. › c', 'x\n' + M + '\n\ny', '\n' + M + ' \n', M + ' \nx', 'x\n' + M + 'p\n　\ny',
        '```\n' + M + 'x\n```\r\n' + M + 'y', '> q\n' + M + 'p\n- l', '1. x\n' + M + 'y\n10. z',
    ]
    texts += pins
    for _ in range(args.random):
        texts.append('\n'.join(rand_line(r) for _ in range(r.randint(1, 10))))
    return texts


def gen_cases():
    cases = []
    for t in gen_texts():
        cases.append({'p': 'S', 's': 0, 't': hx(t)})
        for s in (0, 1):
            for p in ('B', 'E', 'P'):
                cases.append({'p': p, 's': s, 't': hx(t)})
    return cases


def harness_line(cs):
    return f"{cs['p']} {cs['s']} {cs['t'] or '-'}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err, txt_waits)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    if backend == 'llvm':
        errs = full['errors']
        if full['rc'] == 0 or not errs or errs[0].get('code') != LLVM_WAIT[0] or LLVM_WAIT[1] not in json.dumps(errs[0], ensure_ascii=False):
            return None, f'rs/llvm: expected the {LLVM_WAIT} refusal, got rc={full["rc"]} {errs or full["stderr"]}', False
        waits = True
        src = root.read_text()
        assert src.count(MARK) == 1
        pre = out / 'pre'
        pre.mkdir(exist_ok=True)
        (pre / 'root.pruv').write_text(src[:src.index(MARK)])
        sol = g.compile_pruv('rs', str(pre / 'root.pruv'), str(pre), backend, ['--manifest', str(manifest(pre / 'root.pruv'))])
    else:
        sol = full
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], False
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'narration', str(out))
        if err:
            raise RuntimeError(err)
    txt = Path(sol['rs'])
    if waits:
        txt = out / 'txt_wait.rs'
        txt.write_text('pub fn split_progress_progress(_t: &str, _s: bool) -> Vec<String> { vec![] }\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HAND)).replace('@TXTWAIT@', 'true' if waits else 'false')
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None, waits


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


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 (ASCII trim / \s) makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and res[lane] == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, _ = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kinds}; Pruv cells waiting (Vec<String> entry, no C ABI): {waits}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('fence_min3', '  if j - i < 3 {', '  if j - i < 2 {'),
    ('close_len', 'close.len >= fence_len', 'close.len > fence_len'),
    ('close_ch', 'close.ch == fence_ch &&', 'close.ch >= 0 &&'),
    ('fence_cr', 'if t[k] == 13 || (t[k] == 226', 'if t[k] == 12 || (t[k] == 226'),
    ('list_9', 'd > a && d - a <= 9', 'd > a && d - a <= 10'),
    ('cell_3', '  if hi - lo < 3 {\n    return false;', '  if hi - lo < 2 {\n    return false;'),
    ('next_sep', '|| (!last && is_separator(', '|| (false && is_separator('),
    ('table_reset', '          in_table = false;\n        } else if', '          in_table = in_table;\n        } else if'),
    ('hidden_last', 'streaming && last && b - a == 3', 'streaming && b - a == 3'),
    ('inline_space', 't[k + p] == 32 && is_mark', 't[k + p] == 9 && is_mark'),
    ('from_5', 'from = k + p + 5;', 'from = k + p + 4;'),
    ('ellipsis', 't[i + 2] == 166', 't[i + 2] == 167'),
    ('run_2', '          if run <= 2 {', '          if run <= 3 {'),
    # not a mutant: `if gap {` alone is equivalent, since a gap line pushed before any text is a leading blank line,
    # which the trim after the loop removes either way (README).
    ('near_after', '|| (j < count && vec_get::<Item>(items, j).kind == PROGRESS)', '|| (false && j < count)'),
    ('ends_hidden', 'if kind != HIDDEN && !blank_item(', 'if !blank_item('),
    ('progress_blank', 'span_ok(text, s, e) && !is_blank(text, s, e) && is_char_boundary', 'span_ok(text, s, e) && is_char_boundary'),
    ('sep_outer', '  if lo < hi && t[lo] == 124 {', '  if false && lo < hi && t[lo] == 124 {'),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err, waits = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('; the Pruv progress lane waits (Vec<String> entry, no C ABI)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} n={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
            elif waits and lane == 'progress_hand':
                print(f"  {lane:<14} n={n:<7} hand {j['median_ns']:>12}")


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
