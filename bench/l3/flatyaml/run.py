"""LMAP-BF runner: generated cases (boundaries + random) judged by Node on the Lair source at 7afd7290, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf|hand] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]
`--only hand` judges the hand alone (the hand built as both harness lanes), for use before root.pruv builds."""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '7afd7290'
SOURCE = 'src/backend/migrate/other-tool-rules.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'hand'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='parse:M,parse:L,split:M,split:L,points:M,points:L',
                help='perf cells: parse / split (M 2 KB, L 1 MB with 10,000 keys and a 10,000-item block list), '
                     'points (M 1 path, L 10,000 paths)')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/flatyaml.rs'

# The exact source lines judged, in order; each piece asserted once against the file at LAIR_COMMIT: TREE_DEPTH (23,
# used by RULE_PLACES), DETAIL_LIMIT (29), the RuleJudge / RuleBase / RuleShape / RulePlace types (39-61), MD / MD_TXT
# (63-64), RULE_PLACES (73-104), lowerLast, the four derived tables and pointsAtToolRule (106-126), FrontValue,
# Frontmatter, splitInline, stripComment, scalar, parseFlatYaml, splitFrontmatter (128-245), textOf, listOf, flagOf,
# detailOf (251-261) and aiderReads (470-474). classify / triggerClass / collect* / walk* / addFile / userBase are not
# ported. The private pieces are exported by one appended line (EXPORTS).
PIECES = [
    # lines 23-23
    r'''export const TREE_DEPTH = 3;''',
    # lines 29-29
    r'''export const DETAIL_LIMIT = 200;''',
    # lines 39-61
    r'''export type RuleJudge = 'always' | 'cursor' | 'windsurf' | 'devin' | 'copilot' | 'cline' | 'roo' | 'mode';

/** 위치의 기준 폴더: project 는 폴더와 Git 뿌리 두 곳, home 은 사용자 홈, copilot-home 은 COPILOT_HOME 또는 ~/.copilot, devin-config 는 ~/.config/devin(Windows 는 %APPDATA%\devin) */
export type RuleBase = 'project' | 'home' | 'copilot-home' | 'devin-config';

/**
 * 위치 모양: file 파일 하나, tree 폴더 안(suffix 로 거른다), file-or-tree 파일일 수도 폴더일 수도 있음(.clinerules),
 * mode-tree path 로 시작하는 폴더마다(`.roo/rules-{mode}`), mode-file path 로 시작하는 파일마다(`.roorules-{mode}`), aider 설정 파일의 `read:` 가 가리키는 파일
 */
export type RuleShape = 'file' | 'tree' | 'file-or-tree' | 'mode-tree' | 'mode-file' | 'aider';

export interface RulePlace {
  tool: RuleToolId;
  base: RuleBase;
  /** 기준 폴더에서 `/` 로 나눈 상대 경로 */
  path: string;
  shape: RuleShape;
  /** tree 안에서 받는 파일 이름 끝(소문자) */
  suffix?: readonly string[];
  /** tree 재귀 깊이(없으면 1) */
  depth?: number;
  judge: RuleJudge;
}''',
    # lines 63-64
    r'''const MD = ['.md'] as const;
const MD_TXT = ['.md', '.txt'] as const;''',
    # lines 73-104
    r'''export const RULE_PLACES: readonly RulePlace[] = [
  { tool: 'cursor', base: 'project', path: '.cursor/rules', shape: 'tree', suffix: ['.mdc'], depth: TREE_DEPTH, judge: 'cursor' },
  { tool: 'cursor', base: 'project', path: '.cursorrules', shape: 'file', judge: 'always' },
  { tool: 'cursor', base: 'home', path: '.cursor/rules', shape: 'tree', suffix: ['.mdc'], depth: TREE_DEPTH, judge: 'cursor' },
  { tool: 'windsurf', base: 'project', path: '.windsurf/rules', shape: 'tree', suffix: MD, judge: 'windsurf' },
  { tool: 'windsurf', base: 'project', path: '.windsurfrules', shape: 'file', judge: 'always' },
  { tool: 'windsurf', base: 'home', path: '.codeium/windsurf/memories/global_rules.md', shape: 'file', judge: 'always' },
  { tool: 'devin', base: 'project', path: '.devin/rules', shape: 'tree', suffix: MD, judge: 'devin' },
  { tool: 'devin', base: 'project', path: '.devin/global_rules.md', shape: 'file', judge: 'always' },
  { tool: 'devin', base: 'home', path: '.devin/rules', shape: 'tree', suffix: MD, judge: 'devin' },
  { tool: 'devin', base: 'home', path: '.devin/global_rules.md', shape: 'file', judge: 'always' },
  { tool: 'devin', base: 'devin-config', path: 'AGENTS.md', shape: 'file', judge: 'always' },
  { tool: 'gemini', base: 'project', path: 'GEMINI.md', shape: 'file', judge: 'always' },
  { tool: 'gemini', base: 'home', path: '.gemini/GEMINI.md', shape: 'file', judge: 'always' },
  { tool: 'copilot', base: 'project', path: '.github/copilot-instructions.md', shape: 'file', judge: 'always' },
  { tool: 'copilot', base: 'project', path: '.github/instructions', shape: 'tree', suffix: ['.instructions.md'], depth: TREE_DEPTH, judge: 'copilot' },
  { tool: 'copilot', base: 'copilot-home', path: 'copilot-instructions.md', shape: 'file', judge: 'always' },
  { tool: 'copilot', base: 'copilot-home', path: 'instructions', shape: 'tree', suffix: ['.instructions.md'], depth: TREE_DEPTH, judge: 'copilot' },
  { tool: 'aider', base: 'project', path: '.aider.conf.yml', shape: 'aider', judge: 'always' },
  { tool: 'aider', base: 'home', path: '.aider.conf.yml', shape: 'aider', judge: 'always' },
  { tool: 'cline', base: 'project', path: '.clinerules', shape: 'file-or-tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'cline' },
  { tool: 'cline', base: 'project', path: '.cline/rules', shape: 'tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'cline' },
  { tool: 'cline', base: 'home', path: 'Documents/Cline/Rules', shape: 'tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'cline' },
  { tool: 'cline', base: 'home', path: '.cline/rules', shape: 'tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'cline' },
  { tool: 'cline', base: 'home', path: 'Cline/Rules', shape: 'tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'cline' },
  { tool: 'roo', base: 'project', path: '.roo/rules', shape: 'tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'roo' },
  { tool: 'roo', base: 'project', path: '.roorules', shape: 'file', judge: 'always' },
  { tool: 'roo', base: 'project', path: '.roo/rules-', shape: 'mode-tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'mode' },
  { tool: 'roo', base: 'project', path: '.roorules-', shape: 'mode-file', judge: 'mode' },
  { tool: 'roo', base: 'home', path: '.roo/rules', shape: 'tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'roo' },
  { tool: 'roo', base: 'home', path: '.roo/rules-', shape: 'mode-tree', suffix: MD_TXT, depth: TREE_DEPTH, judge: 'mode' },
];''',
    # lines 106-126
    r'''// ---- 경로 조각 판정 ----

const lowerLast = (path: string): string => path.split('/').pop()!.toLowerCase();
// 파일 이름(file·file-or-tree·mode-file). Devin 의 AGENTS.md 는 흔한 이름이라 뺀다
const RULE_FILE_NAMES: ReadonlySet<string> = new Set(
  RULE_PLACES.filter(place => (place.shape === 'file' || place.shape === 'file-or-tree' || place.shape === 'mode-file') && place.path !== 'AGENTS.md')
    .map(place => lowerLast(place.path)),
);
// `.roorules-` 처럼 모드 이름이 뒤따르는 파일 이름 머리
const RULE_FILE_PREFIXES: readonly string[] = RULE_PLACES.filter(place => place.shape === 'mode-file').map(place => lowerLast(place.path));
// 점으로 시작하는 폴더의 규칙 폴더 조각(`/.cursor/rules/`). mode-tree 는 `/.roo/rules` 로 시작하면 된다. `.clinerules` 폴더도 여기서 잡힌다
const RULE_DIR_FRAGMENTS: readonly string[] = RULE_PLACES.filter(place => (place.shape === 'tree' || place.shape === 'file-or-tree') && place.path.startsWith('.')).map(place => `/${place.path.toLowerCase()}/`);
const RULE_DIR_PREFIXES: readonly string[] = RULE_PLACES.filter(place => place.shape === 'mode-tree' && place.path.startsWith('.')).map(place => `/${place.path.toLowerCase()}`);

/** 실제 경로가 다른 도구의 규칙 파일·폴더를 가리키는 모양인가(경로 조각만 본다. 파일을 읽지 않고 상한 있는 목록에 기대지 않는다. Windows 구분자 포함) */
export function pointsAtToolRule(realPath: string): boolean {
  const path = `/${realPath.replace(/\\/g, '/').toLowerCase()}`;
  const name = lowerLast(path);
  if (RULE_FILE_NAMES.has(name) || RULE_FILE_PREFIXES.some(prefix => name.startsWith(prefix))) return true;
  return RULE_DIR_FRAGMENTS.some(fragment => path.includes(fragment)) || RULE_DIR_PREFIXES.some(prefix => path.includes(prefix));
}''',
    # lines 128-245
    r'''// ---- 앞머리 해석 ----

export type FrontValue = string | string[];

/**
 * 앞머리(평평한 key: value). broken 은 이 해석기가 못 읽는 줄이 있었다는 뜻이다(들여쓴 줄, 여러 줄 `[` 목록 같은 모르는 문법 포함).
 */
export interface Frontmatter { values: Record<string, FrontValue>; broken: boolean }

/** 따옴표 밖에서 쉼표로 나눈다 */
function splitInline(text: string): string[] {
  const out: string[] = [];
  let quote = '';
  let current = '';
  for (const char of text) {
    if (quote) { current += char; if (char === quote) quote = ''; }
    else if (char === '"' || char === "'") { quote = char; current += char; }
    else if (char === ',') { out.push(current); current = ''; }
    else current += char;
  }
  out.push(current);
  return out;
}

/** 값 줄에서 따옴표 밖 ` #` 뒤 주석을 뗀다. 따옴표는 값이 시작하는 자리(처음, `[` 뒤, `,` 뒤)에서만 연다 */
function stripComment(raw: string): string {
  let quote = '';
  let last = '';
  for (let index = 0; index < raw.length; index += 1) {
    const char = raw[index]!;
    if (quote) {
      if (char === '\\' && quote === '"') index += 1;
      else if (char === quote) quote = '';
    } else if ((char === '"' || char === "'") && (last === '' || last === '[' || last === ',')) quote = char;
    else if (char === '#' && (index === 0 || /\s/.test(raw[index - 1]!))) return raw.slice(0, index);
    if (!/\s/.test(char)) last = char;
  }
  return raw;
}

/** 값 하나: 따옴표 밖 ` #` 주석을 떼고 앞뒤 공백과 짝이 맞는 따옴표를 벗긴다 */
function scalar(raw: string): string {
  let text = raw.trim();
  const first = text[0];
  if (first === '"' || first === "'") {
    const end = text.indexOf(first, 1);
    if (end > 0) return first === '"' ? text.slice(1, end).replace(/\\"/g, '"') : text.slice(1, end);
  }
  const hash = text.search(/\s#/);
  if (hash >= 0) text = text.slice(0, hash).trim();
  return text;
}

/**
 * 평평한 YAML(key: value) 해석. 인라인 `[a, b]`·블록 `- x` 목록, 따옴표, CRLF 를 다룬다. `|`·`>` 블록 글은 줄을 이어 한 글로 받는다.
 * 중첩 맵 같은 모르는 모양은 broken 으로 알리고 가능한 만큼만 담는다. 새 의존 없이 쓰는 작은 해석기이고 SKILL 전용 parseFrontmatter 와 별개다.
 */
export function parseFlatYaml(text: string): Frontmatter {
  const values: Record<string, FrontValue> = {};
  let broken = false;
  const lines = text.replace(/^﻿/, '').split(/\r\n|\n|\r/);
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index]!;
    if (!line.trim() || line.trimStart().startsWith('#')) continue;
    const match = /^([A-Za-z_][\w.\- ]*?)\s*:(?:[ \t]+(.*))?$/.exec(line);
    if (!match) {
      broken = true;
      continue;
    }
    const key = match[1]!;
    const rest = stripComment(match[2] ?? '').trim();
    if (rest === '' || rest.startsWith('#')) {
      // 값이 없으면 뒤따르는 `- x` 줄을 목록으로 모은다
      const items: string[] = [];
      let cursor = index + 1;
      for (; cursor < lines.length; cursor += 1) {
        const next = lines[cursor]!;
        if (!next.trim() || next.trimStart().startsWith('#')) continue;
        const item = /^\s*-(?:\s+(.*))?$/.exec(next);
        if (!item) break;
        items.push(scalar(item[1] ?? ''));
      }
      if (items.length) { values[key] = items; index = cursor - 1; } else values[key] = '';
      continue;
    }
    if (/^[|>][+-]?\d?$/.test(rest)) {
      const parts: string[] = [];
      let cursor = index + 1;
      for (; cursor < lines.length; cursor += 1) {
        const next = lines[cursor]!;
        if (next.trim() && !/^\s/.test(next)) break;
        parts.push(next.trim());
      }
      values[key] = parts.join('\n').trim();
      index = cursor - 1;
      continue;
    }
    if (rest.startsWith('[')) {
      if (!rest.endsWith(']')) { broken = true; values[key] = ''; continue; }
      const inner = rest.slice(1, -1);
      values[key] = inner.trim() ? splitInline(inner).map(scalar).filter(item => item !== '') : [];
      continue;
    }
    values[key] = scalar(rest);
  }
  return { values, broken };
}

/** 맨 앞 `---` 줄과 다음 `---`(또는 `...`) 줄 사이를 앞머리로 읽고 나머지를 본문으로 돌려준다. 앞머리가 없거나 닫히지 않으면 전체가 본문이다. 앞 BOM 은 뗀다 */
export function splitFrontmatter(raw: string): { front?: Frontmatter; body: string } {
  const text = raw.charCodeAt(0) === 0xfeff ? raw.slice(1) : raw;
  const open = /^---[ \t]*(?:\r\n|\n|\r)/.exec(text);
  if (!open) return { body: text };
  const rest = text.slice(open[0].length);
  const close = /(?:^|\r\n|\n|\r)(?:---|\.\.\.)[ \t]*(?:\r\n|\n|\r|$)/.exec(rest);
  if (!close) return { body: text };
  return { front: parseFlatYaml(rest.slice(0, close.index)), body: rest.slice(close.index + close[0].length) };
}''',
    # lines 251-261
    r'''const textOf = (value: FrontValue | undefined): string => (typeof value === 'string' ? value.trim() : '');
const listOf = (value: FrontValue | undefined): string[] => (Array.isArray(value) ? value.filter(item => item !== '') : textOf(value) ? [textOf(value)] : []);
const flagOf = (value: FrontValue | undefined): boolean => textOf(value).toLowerCase() === 'true';

/** 조건 글: 제어 문자를 공백으로 바꾸고 200자까지 */
function detailOf(value: string | string[] | undefined): string | undefined {
  const joined = Array.isArray(value) ? value.join(', ') : value ?? '';
  // eslint-disable-next-line no-control-regex
  const clean = joined.replace(/[\u0000-\u001f\u007f]+/g, ' ').trim();
  return clean ? [...clean].slice(0, DETAIL_LIMIT).join('') : undefined;
}''',
    # lines 470-474
    r'''/** Aider 설정의 `read:` 값(문자열 하나나 목록) */
function aiderReads(text: string): string[] {
  const value = parseFlatYaml(text).values.read;
  return (Array.isArray(value) ? value : value ? [value] : []).filter(item => item !== '');
}''',
]
EXPORTS = ('export { splitInline, stripComment, scalar, detailOf, aiderReads, textOf, listOf, flagOf, lowerLast, '
           'RULE_FILE_NAMES, RULE_FILE_PREFIXES, RULE_DIR_FRAGMENTS, RULE_DIR_PREFIXES };')

# kd1.ts (README KD-1): `trim()`, `trimStart()` and `\s` of the ASCII white space only (JS also has NBSP, U+2028, BOM,
# U+3000, ...). kd12.ts: kd1.ts and KD-2: ASCII `toLowerCase()`. spec.ts: kd12.ts and KD-3: `values` has no prototype,
# so a `__proto__` key is a plain key (on `{}` it sets the prototype and is not an own key). (old, new, count) edits.
WS = r'[\t\n\v\f\r ]'
KD1_EDITS = [
    ('.trim()', rf".replace(/^{WS}+|{WS}+$/g, '')", 11),
    ('.trimStart()', rf".replace(/^{WS}+/, '')", 2),
    (r'\s', WS, 7),
]
KD2_EDITS = [('.toLowerCase()', '.replace(/[A-Z]+/g, c => c.toLowerCase())', 5)]
KD3_EDITS = [('const values: Record<string, FrontValue> = {};',
              'const values: Record<string, FrontValue> = Object.create(null);', 1)]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SOURCE).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), kd1.ts, kd12.ts, spec.ts"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    for w in PIECES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    s = '\n\n'.join(PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for name, edits in (('kd1.ts', KD1_EDITS), ('kd12.ts', KD2_EDITS), ('spec.ts', KD3_EDITS)):
        for old, new, count in edits:
            assert s.count(old) == count, (old, s.count(old))
            s = s.replace(old, new)
        (dst / name).write_text(s)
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


E = '😀'
LS, PS, NB = '\u2028', '\u2029', '\u00a0'
BOM = '\ufeff'

# pointsAtToolRule: every table row, case, Windows separators, near misses, the KD-2 chars (İ lowers to i + U+0307,
# the Kelvin sign to k; no table text has a k or an i before the char after it, so nothing changes)
P_PATHS = [
    '', '/', '\\', 'a', '.cursorrules', '/x/.cursorrules', 'C:\\x\\.CursorRules', '/x/.cursorrules/', '/x/.cursorrulesx',
    '.cursor/rules/a.mdc', '/x/.cursor/rules', '/x/.cursor/rules/', '/x/.CURSOR/RULES/a', 'x\\.cursor\\rules\\a.mdc',
    '/x/.windsurf/rules/a.md', '/x/.windsurfrules', '/x/global_rules.md', '/x/GLOBAL_RULES.MD', '/x/.devin/rules/a',
    '/x/AGENTS.md', '/x/agents.md', '/x/GEMINI.md', '/x/gemini.md', '/x/copilot-instructions.md', '/x/.github/instructions/a',
    '/x/instructions/a', '/x/.aider.conf.yml', '/x/.clinerules', '/x/.clinerules/a.md', '/x/.cline/rules/a', '/x/Cline/Rules/a',
    '/x/Documents/Cline/Rules/a.md', '/x/.roo/rules/a', '/x/.roo/rules-code/a', '/x/.roo/rulesx', '/x/.roo/rule',
    '/x/.roorules', '/x/.roorules-', '/x/.roorules-code', '/x/.ROORULES-Code', '/x/a.roorules-', '/x/.roorule',
    '.roo/rules', 'roo/rules/x', '/x/.cursor\\rules/a', '/x/.wİndsurfrules', '/x/.devİn/rules/a', '/x/gemİnİ.md',
    '/x/.roorules-\u212a', '/x/.\u212aursorrules', '/x/İ/.cursorrules', '/x/\u212a/.roo/rules', '/x/.ROO/RULES',
    '/x/.cursor/rules' + E, '/x/' + E + '/.clinerules', '/x/가/.roorules', '/x/.Roo/Rules-',
]
P_SEGS = ['.cursor', 'rules', '.cursorrules', '.windsurf', '.windsurfrules', 'global_rules.md', '.devin', 'AGENTS.md',
          'GEMINI.md', '.github', 'instructions', 'copilot-instructions.md', '.clinerules', '.cline', 'Cline', 'Rules',
          '.roo', 'rules-', 'rules-code', '.roorules', '.roorules-', '.roorules-x', 'src', 'a.md', 'İ', '\u212a', E, '가',
          'x', '', 'Documents']


def p_rand(r):
    segs = [r.choice(P_SEGS) for _ in range(r.randint(0, 5))]
    segs = [s.upper() if r.random() < 0.2 else s for s in segs]
    out = ''
    for k, s in enumerate(segs):
        out += (r.choice(['/', '\\']) if k else r.choice(['', '/', 'C:\\'])) + s
    return out


# parseFlatYaml lines: key forms (ok and broken), value forms, comments, quotes, inline / block lists, block text,
# U+2028 / U+2029 (JS `.` does not match them), the KD-1 spaces, `__proto__` (KD-3)
Y_LINES = [
    'key: value', 'key:value', 'key:', 'key: ', 'key:\t', 'key:\t\tv', 'Key_1.a-b c: v', 'k : v', 'k\t: v', 'k' + NB + ': v',
    ' k: v', '1k: v', '-k: v', 'k.: v', 'k: "a # b" # c', "k: 'it''s'", 'k: "a\\"b" x', 'k: a #b', 'k: a#b', 'k: #only',
    'k:  # only', 'k: [a, b]', 'k: [a, "b, c", \'d\']', 'k: []', 'k: [ ]', 'k: [', 'k: [a, b', 'k: [a] # c',
    'k: [, a,, ]', 'k: [#x]', 'k: ["#", b # c]', 'k: [a]x', 'k: |', 'k: >+2', 'k: |-', 'k: >9', 'k: |x', 'k: ||', 'k: >-10',
    '  - item', '- item', '-item', '-', '- ', '  -  "q" # c', "- 'a, b'", '- [a]', '-\titem', '- a' + LS + 'b',
    '-' + NB + 'a', 'k: a' + LS + 'b', 'k: a' + PS, LS, 'k:' + LS, '# comment', '   # c', '', '   ', '\t', NB, '__proto__: x',
    '__proto__: [a]', '__proto__:', 'constructor: y', 'toString: z', 'read: a.md', 'read:', 'k: ' + NB + 'v' + NB,
    'k:' + NB + 'v', 'k: v\u3000', 'k: "unterminated', 'k: "a" "b"', 'k: 가나 # 주석', 'k: ' + E + ' x', 'k: a ' + NB + '#c',
    'key:: v', 'a.b: v', 'a b: v', 'a b : v', 'k: \'a\' # c', 'k: "a" #', 'k:\tv # c', 'k: v\t#c', 'k: \\"x', 'k: x\\',
    '  more text', '\tmore', ' ', 'k:\x0bv', 'k: \x0cv', 'k: v\x0b', 'k: a\x00b', 'k: [a' + LS + ']', 'k: [ "a" ]',
    '\u3000k: v', BOM + 'k: v',
]
Y_ENDS = ['\n', '\r\n', '\r', '\n\n', '\r\r\n']

Y_PINS = [
    '', '\n', BOM, BOM + 'k: v', BOM + BOM + 'k: v', 'k: v', 'k: v\n', 'k: v\r\nj: w', 'k: v\rj: w', 'k: v\n\rj: w',
    # duplicates: first position, last value; old list items go
    'k: a\nk: b', 'k:\n- x\n- y\nj: 1\nk: b', 'k: a\nj: 1\nk:\n- x', 'k:\n- x\nk:\n- y\n- z', 'k: [a, b]\nk: [c]',
    'k: [a]\nj:\n- b\nk: |\n  t', 'k:\n- a\nk:', 'a: 1\nb: 2\na:\n  - x\nb: [y]\na: z',
    # block lists
    'k:\n  - a\n  - "b # c" # d\n\n  # note\n  - c\nj: v', 'k:\n-\n- \n- x', 'k:\n  -\tx\n  -y', 'k: # c\n- a',
    'k:\n- a\n  b: c', 'k:\nj: v', 'k:\n\n\n', 'k:\n- a' + LS + 'b\n- c', 'k:\n- a\n- b',
    # block text
    'k: |\n  line one\n\n  line two\n\nj: v', 'k: >+2\n\ta\n \n  b  \n', 'k: |\nj: v', 'k: |\n\n\n', 'k: |\n x\n' + NB + 'y\nz: 1',
    'k: |\n  a\n  - b\nj: [x]', 'k: >\n  a\n  b:\n  c', 'k: |\r\n  a\r\n\r\n  b\r\n', 'k: |\r\n  a\r\n  b',
    # inline
    'k: [a, "b, c", \'d, e\', "", \'\', f]', 'k: [ ]', 'k: ["a" # c]', 'k: [a, b # c', 'k: [a, \'b # c\']',
    # broken lines
    'nested:\n  inner: 1', '  k: v', 'k v', ': v', 'k:v\nj: w',
    # __proto__ (KD-3)
    '__proto__: x\nk: v', '__proto__: [a, b]\nk: v', '__proto__:\n- a\nread: b', 'k: v\n__proto__: y\nk: w',
]


def y_rand(r):
    n = r.choice([0, 1, 2, 3, 5, 8, 15])
    s = BOM if r.random() < 0.1 else ''
    for k in range(n):
        s += r.choice(Y_LINES)
        if k < n - 1 or r.random() < 0.5:
            s += r.choice(Y_ENDS)
    return s


S_PINS = [
    '', '---', '---\n', '---\n---', '---\n---\n', '---\n...', '---\n...\n', '---\nk: v\n---\nbody', '---\r\nk: v\r\n---\r\nbody',
    '---\rk: v\r---\rbody', '--- \t\nk: v\n... \t\nbody', '---x\nk: v\n---\n', '----\nk: v\n---\n', ' ---\nk: v\n---\n',
    BOM + '---\nk: v\n---\nb', BOM + BOM + '---\nk: v\n---\nb', BOM + 'no front', 'no front\n---\n', '---\nk: v\n--- x\nj: w\n---\nbody',
    '---\nk: v\n---  \r\nb', '---\nk: v\n.... \nj: w\n...', '---\nk: v\n---', '---\r\r---', '---\r\n---', '---\n\n---\n',
    '---\nk: v\n-- -\n', '---\nk: v\n --- \n---\n', '---\nk: v\n---\n---\n', '---\n' + BOM + 'k: v\n---\n',
    '---\nk: v\n---' + LS + '\n---\nb', '---\nk: v\nnested:\n  x: 1\n---\nbody', '---\n__proto__: a\nread: b\n---\n',
    '---\t\t\nk: [a, b]\n...\r\n\r\nbody\r\n', '---\nk: |\n  a\n---\nbody', '---\nk: |\n  a\n  ---\nb: c\n---\n',
]
S_DELIMS = ['---', '...', '--- ', '---\t', '-- ', '----', ' ---', '..', '...x']


def s_rand(r):
    s = BOM if r.random() < 0.15 else ''
    if r.random() < 0.9:
        s += r.choice(['---', '--- ', '---\t', '----', '-- ']) + r.choice(Y_ENDS[:3])
    s += y_rand(r)
    if r.random() < 0.85:
        s += r.choice(Y_ENDS[:3] + ['']) + r.choice(S_DELIMS) + r.choice(Y_ENDS[:3] + [''])
    if r.random() < 0.6:
        s += y_rand(r)
    return s


A_PINS = [
    '', 'read: a.md', 'read: [a, b]', 'read:\n  - a\n  - b', 'read:', 'read: ""', "read: ''", 'read: [a, "", b]',
    'read:\n- ""\n- x', 'read: a\nread: [b]', 'read: [a]\nread: b', 'read:\n- a\nread:', 'Read: a', 'READ: a',
    '__proto__: x\nread: y', '__proto__: [read]\nk: v', 'read: |\n  a\n  b', 'read : x', 'read: [ ]', 'read: "a" # c',
    'model: x\nread:\n  - CONVENTIONS.md\n  - "docs/a b.md"\nauto-commits: false', BOM + 'read: x', 'reads: x', 'read.x: y',
]


def a_rand(r):
    s = y_rand(r)
    for _ in range(r.randint(1, 2)):
        lines = s.split('\n')
        at = r.randint(0, len(lines))
        lines.insert(at, r.choice(['read: a.md', 'read:', 'read: [x, "y"]', 'read:\n- p\n- q', 'read: |\n  t']))
        s = '\n'.join(lines)
    return s


# value fns: (kind, text, items); kind -1 undefined, 0 text, 1 list
V_TEXTS = ['', ' ', 'true', 'TRUE', ' True ', 'tRuE\n', 'trué', 'true' + NB, NB + 'true', 'truex', 'false', 'tru',
           'x\x00y\x01\x1fz\x7f', '\x80\x9f', '\t\n a \r\n', 'a' * 199, 'a' * 200, 'a' * 201, 'a' * 250, E * 199, E * 200,
           E * 201, 'é' * 199 + E * 5, '가' * 300, ' ' * 5 + 'a' * 200 + ' ' * 5, ('ab\x00\x01' * 70), '\x00' * 5,
           '\x00a\x00', 'x' + '\x00' * 3 + 'y', NB * 3, '\u3000x\u3000', 'a' * 198 + '\x00\x00\x00b', '\x7f', BOM + 'true']
V_ITEMS = [[], [''], ['', ''], ['a'], ['a', ''], ['a', 'b'], [' a ', 'b\n'], ['abc'] * 80, [E * 3] * 100, ['\x00'] * 3,
           [' ', ' '], ['true'], ['a' * 199, 'b'], ['a' * 198], [E * 198, 'x'], ['é'] * 101, ['\x1f', 'x', '\x7f']]


def v_case(kind, text, items):
    return {'p': 'V', 'kind': kind, 'text': one(text), 'items': [one(x) for x in items]}


C_TEXTS = [
    '', 'a', 'a,b', '"a,b",c', "'a,b',c", '"a\',b",c', 'a"b,c"', ',', ',,', ' "x" ', '"x', "'x'", '"a\\"b"', '"a" # c',
    'a #c', 'a#c', '#c', ' #c', '\t#c', NB + '#c', 'a' + NB + '#c', '"#"', 'x "#" # y', '["a", "b # c"] # d', '[a,"b"#c',
    ',"a#b"', '"a\\" # c"', 'a \\" #', "'a\\' # b", E + ' # x', 'a  #', '  ', '""', "''", '"\'"', '\'"\'', 'a, "b #c", d',
    ' "a" , \'b\' ', '"a"b', "'a'b # c", 'x\u3000#y', 'a\x0b#b', '[a, \'b', '"' + E + ',x"', 'a' + LS + '#b',
]
C_ALPHA = ['a', ' ', '\t', '"', "'", ',', '#', '\\', '[', ']', NB, E, 'é', 'x y', '\r', '\x0b', '\x0c']


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'L'}]
    cases += [{'p': 'P', 'text': one(t)} for t in P_PATHS]
    cases += [{'p': 'Y', 'text': one(t)} for t in Y_PINS + Y_LINES]
    cases += [{'p': 'S', 'text': one(t)} for t in S_PINS]
    cases += [{'p': 'A', 'text': one(t)} for t in A_PINS]
    for kind in (-1, 0):
        cases += [v_case(kind, t, []) for t in V_TEXTS]
    cases += [v_case(1, '', items) for items in V_ITEMS]
    cases += [{'p': 'C', 'text': one(t)} for t in C_TEXTS]
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            cases.append({'p': 'P', 'text': one(p_rand(r))})
        elif k < 0.45:
            cases.append({'p': 'Y', 'text': one(y_rand(r))})
        elif k < 0.65:
            cases.append({'p': 'S', 'text': one(s_rand(r))})
        elif k < 0.75:
            cases.append({'p': 'A', 'text': one(a_rand(r))})
        elif k < 0.88:
            kind = r.choice([-1, 0, 1])
            pool = V_TEXTS + C_TEXTS
            items = [r.choice(pool) for _ in range(r.choice([0, 1, 2, 3, 10, 70]))] if kind == 1 else []
            cases.append(v_case(kind, r.choice(pool) if kind == 0 else '', items))
        else:
            cases.append({'p': 'C', 'text': one(''.join(r.choice(C_ALPHA) for _ in range(r.randint(0, 12))))})
    return cases


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'V':
        t += [str(cs['kind']), cs['text'], str(len(cs['items']))] + cs['items']
    elif p != 'L':
        t += [cs['text']]
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = ('impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(self) -> Vec<i64> { self.as_slice().to_vec() } }\n'
           'impl Str for sol::pruv_owned::PruvOwned<u8> { fn s(self) -> String { self.into_string().unwrap() } }')


def build(backend, tag, root=None):
    """root: optional mutant root.pruv; backend 'hand' builds the hand as both lanes. Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if backend == 'hand':
        sol = {'rs': str(HAND), 'll': None}
    else:
        root = root or ROOT
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'flatyaml', str(out))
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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, kd1, kd12, want = e.split('\t')
        for name, a, b in (('KD-1', ts, kd1), ('KD-2', kd1, kd12), ('KD-3', kd12, want)):
            if a != b:
                kd.append(f"{name}:{cs['p']}")
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def show_text(cs):
    def dec(rc):
        if rc == '-':
            return ''
        return ''.join(bytes.fromhex(h).decode() * int(k) for h, k in (x.split('*') for x in rc.split(',')))
    d = dict(cs)
    for f in ('text',):
        if f in d:
            d[f] = dec(d[f])
    if 'items' in d:
        d['items'] = [dec(x) for x in d['items']]
    return json.dumps(d, ensure_ascii=False)[:300]


def run_cases(cases, expect, backends):
    failed = False
    for backend in backends:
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
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, show_text(cs), '\n    want', want[:300], '\n    got ', got[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# Each `old` must occur exactly once in root.pruv; run.py stops on the first that does not (fix the list after edits).
MUTANTS = [
    # Written against the hand's text in the Pruv style of plantidy/root.pruv (`t[k]`, `k = k + 1`); root.pruv did not
    # exist when this list was written, so run_mutants prints the entries whose `old` is not found exactly once as
    # PENDING (fix them against root.pruv) and runs the rest.
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('upper_set', 'return b >= 65 && b <= 90;', 'return b >= 66 && b <= 90;'),
    ('key_first', '|| (c >= 97 && c <= 122) || c == 95', '|| (c >= 97 && c <= 122)'),
    ('key_char_space', '|| c == 46 || c == 45 || c == 32', '|| c == 46 || c == 45'),
    ('value_tab', 't[v] != 32 && t[v] != 9', 't[v] != 32'),
    ('line_sep', 't[k + 2] == 168 || t[k + 2] == 169', 't[k + 2] == 168'),
    ('strip_hash_space', 'c == 35 && (k == lo || is_space(t[k - 1]))', 'c == 35'),
    ('strip_escape', 'if c == 92 && quote == 34 {', 'if c == 92 {'),
    ('strip_last', '(last == 0 || last == 91 || last == 44)', '(last == 0 || last == 91)'),
    ('scalar_cut', 'while k + 1 < e', 'while k + 2 < e'),
    ('block_digit', 't[p] >= 48 && t[p] <= 57', 't[p] >= 48 && t[p] <= 56'),
    ('block_indent', 'if pa < cb && !is_space(t[ca])', 'if pa < cb && !is_space(t[pa])'),
    ('crlf_line', 'if c == 13 && k + 1 < n && t[k + 1] == 10', 'if c == 13 && k + 1 < n && t[k + 1] == 13'),
    ('bom_byte', 't[lo] == 239', 't[lo] == 238'),
    ('close_dots', '(c == 45 || c == 46) &&', '(c == 45) &&'),
    ('close_first', 'if p == rest {', 'if p == rest + 1 {'),
    ('detail_200', 'ensures result == 200\n{\n  return 200;', 'ensures result == 200\n{\n  return 199;'),
    ('inline_empty', 'if len(item) > 0 {', 'if len(item) >= 0 {'),
    ('roo_prefix', '".roorules-"', '".roorule-"'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        if src.count(old) != 1:
            print(f'mutant {name}: PENDING (`old` found {src.count(old)} times in root.pruv)', flush=True)
            results.append({'mutant': name, 'status': 'pending'})
            continue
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
def run_perf(backends):
    for backend in backends:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} {n:<10} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn and struct names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?(?:fn|struct) (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns/structs in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


BACKENDS = [b for _, b in c.PAIRS]
if args.only == 'hand':
    cases, expect = judged_cases()
    sys.exit(1 if run_cases(cases, expect, ['hand']) else 0)
failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, BACKENDS)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf(BACKENDS)
sys.exit(1 if failed else 0)
