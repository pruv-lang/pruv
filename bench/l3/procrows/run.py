"""LMAP-BB runner: generated cases (boundaries + random) judged by Node on the Lair source at 5a1b2e62, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a perf cell (M/L rows) against
hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5a1b2e62'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='500,20000', help='perf cells: table rows (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/system-resources/processes.ts at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/procrows.rs'

# The exact source lines judged, in order; each asserted once against the file at LAIR_COMMIT: lines 23-47 (MONTHS,
# normalizeStart, parseLstart, parsePs; parseLstart is not ported, it is here because parsePs calls it), 56, 58-68,
# 77-85 and 159-186. MONTHS and TICKS_AT_EPOCH are not exported, so lair.ts appends one export line (EXPORTS).
SRC = 'src/backend/system-resources/processes.ts'
PIECES = [
    (SRC, r'''const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** 같은 ps 출력끼리 비교할 수 있게 공백을 하나로 줄인다(한 자리 날짜 앞의 두 칸 때문). */
export const normalizeStart = (text: string): string => text.replace(/\s+/g, ' ').trim();

/** ps lstart("Sat Nov 29 10:00:00 2026", 이 컴퓨터 시간대)를 ms 로. */
export function parseLstart(text: string): number | null {
  const match = /^[A-Za-z]{3} ([A-Za-z]{3}) +(\d{1,2}) (\d{2}):(\d{2}):(\d{2}) (\d{4})$/.exec(normalizeStart(text));
  const month = match ? MONTHS.indexOf(match[1]) : -1;
  if (!match || month < 0) return null;
  const at = new Date(Number(match[6]), month, Number(match[2]), Number(match[3]), Number(match[4]), Number(match[5])).getTime();
  return Number.isFinite(at) ? at : null;
}

/** ps -ax -o pid=,ppid=,pgid=,pcpu=,rss=,lstart= 출력. rss 는 KiB. */
export function parsePs(output: string): ProcessRow[] {
  const rows: ProcessRow[] = [];
  for (const line of output.split('\n')) {
    const match = /^\s*(\d+)\s+(\d+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s+(.+?)\s*$/.exec(line);
    if (!match) continue;
    const startText = normalizeStart(match[6]);
    rows.push({ pid: Number(match[1]), ppid: Number(match[2]), pgid: Number(match[3]), cpu: Number(match[4]), memory: Number(match[5]) * 1024, start: parseLstart(startText), startText });
  }
  return rows;
}'''),
    (SRC, r'''const TICKS_AT_EPOCH = 621355968000000000;'''),
    (SRC, r'''/** 윈도우 표: "pid,ppid,WorkingSetSize,CreationDate 틱,cpu%" 줄들(cpu 칸은 비어 있을 수 있다). */
export function parseWindowsProcesses(output: string): ProcessRow[] {
  const rows: ProcessRow[] = [];
  for (const line of output.split('\n')) {
    const match = /^\s*(\d+),(\d+),(\d+),(\d+)(?:,(\d*))?\s*$/.exec(line);
    if (!match) continue;
    const ticks = Number(match[4]);
    rows.push({ pid: Number(match[1]), ppid: Number(match[2]), pgid: 0, cpu: match[5] ? Number(match[5]) : null, memory: Number(match[3]), start: ticks > TICKS_AT_EPOCH ? Math.round((ticks - TICKS_AT_EPOCH) / 10_000) : null, startText: '' });
  }
  return rows;
}'''),
    (SRC, r'''/** /proc/<pid>/stat 한 줄에서 시작 틱(22번째 칸)과 utime+stime(14·15번째 칸). 이름(2번째 칸)에 공백·괄호가 있어도 마지막 ')' 뒤부터 센다. */
export function parseProcStat(text: string): { start: number; ticks: number } | null {
  const close = text.lastIndexOf(')');
  if (close < 0) return null;
  const rest = text.slice(close + 2).trim().split(/\s+/);
  const ticks = Number(rest[11]) + Number(rest[12]);
  const start = Number(rest[19]);
  return Number.isFinite(ticks) && Number.isFinite(start) ? { start, ticks } : null;
}'''),
    (SRC, r'''/** 부모 번호로 묶은 색인. */
export function childIndex(rows: readonly ProcessRow[]): Map<number, ProcessRow[]> {
  const index = new Map<number, ProcessRow[]>();
  for (const row of rows) {
    if (row.pid === row.ppid) continue;
    const list = index.get(row.ppid);
    if (list) list.push(row); else index.set(row.ppid, [row]);
  }
  return index;
}

/** root 와 그 자손(root 가 표에 없으면 빈 배열). 고리가 있어도 한 번씩만 센다. 자식의 시작 시각이 부모보다 앞서면(둘 다 값이 있을 때) 부모 번호가 재사용된 남의 프로세스라 따라가지 않는다. */
export function subtreeOf(rootPid: number, byPid: ReadonlyMap<number, ProcessRow>, children: ReadonlyMap<number, ProcessRow[]>): ProcessRow[] {
  const root = byPid.get(rootPid);
  if (!root) return [];
  const seen = new Set<number>([rootPid]);
  const found: ProcessRow[] = [root];
  for (let at = 0; at < found.length; at += 1) {
    const parent = found[at];
    for (const child of children.get(parent.pid) ?? []) {
      if (seen.has(child.pid)) continue;
      if (child.start !== null && parent.start !== null && child.start < parent.start) continue;
      seen.add(child.pid);
      found.push(child);
    }
  }
  return found;
}'''),
]
EXPORTS = 'export { MONTHS, TICKS_AT_EPOCH };'
# spec.ts: the port's rules. KD-1: `\s` and `trim()` are the ASCII white space only (JS also takes NBSP, U+2028, BOM,
# U+3000, ...). KD-3: a `\d+` number field has at most 15 digits (18 for the Windows ticks) and a cpu text at most 15
# digits (else NaN), so every Number() is exact. KD-4: the Windows start is the exact integer rounding (BigInt) of
# (ticks - TICKS_AT_EPOCH) / 10000, not the f64 one. KD-5: a /proc stat field is a 1..15 digit token (Number() also
# takes `+1`, `-1`, `1e3`, `0x1f`, `.5`, `Infinity`, ...).
W = r'[\t\n\v\f\r ]'
SPEC_EDITS = [
    ("text.replace(/\\s+/g, ' ').trim()", f"text.replace(/{W}+/g, ' ').replace(/^ | $/g, '')"),
    (r'/^\s*(\d+)\s+(\d+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s+(.+?)\s*$/',
     f'/^{W}*(\\d{{1,15}}){W}+(\\d{{1,15}}){W}+(\\d{{1,15}}){W}+([\\d.]+){W}+(\\d{{1,15}}){W}+(.+?){W}*$/'),
    ('cpu: Number(match[4])', "cpu: match[4].replace(/\\./g, '').length > 15 ? NaN : Number(match[4])"),
    (r'/^\s*(\d+),(\d+),(\d+),(\d+)(?:,(\d*))?\s*$/',
     f'/^{W}*(\\d{{1,15}}),(\\d{{1,15}}),(\\d{{1,15}}),(\\d{{1,18}})(?:,(\\d{{0,15}}))?{W}*$/'),
    ('const ticks = Number(match[4]);', 'const ticks = BigInt(match[4]);'),
    ('start: ticks > TICKS_AT_EPOCH ? Math.round((ticks - TICKS_AT_EPOCH) / 10_000) : null',
     'start: ticks > BigInt(TICKS_AT_EPOCH) ? Number((ticks - BigInt(TICKS_AT_EPOCH) + 5000n) / 10000n) : null'),
    (r".trim().split(/\s+/);", f".replace(/^{W}+|{W}+$/g, '').split(/{W}+/);"),
    ('const ticks = Number(rest[11]) + Number(rest[12]);\n  const start = Number(rest[19]);',
     'const num = (t: string | undefined): number => t !== undefined && /^\\d{1,15}$/.test(t) ? Number(t) : NaN;\n'
     '  const ticks = num(rest[11]) + num(rest[12]);\n  const start = num(rest[19]);'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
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
    s = '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(text):
    return recipe([(text, 1)])


# KD-1 white space (ASCII and Unicode), KD-3 digit runs at 15/16/18/19 digits, non-ASCII digits
WS = [' ', ' ', ' ', '  ', '\t', '\v', '\f', '\r', ' ', ' ', '　', '﻿', ' ']
NUMS = ['0', '1', '42', '007', '99999', '9' * 15, '1' + '0' * 14, '9' * 16, '1' * 18, '', 'x1', '-1', '١٢', '1.5']
CPUS = ['0.0', '1.5', '12.3', '.5', '5.', '.', '1.2.3', '0', '100.0', '9' * 15, '0.' + '0' * 14 + '1', '1' * 16,
        '0' * 15 + '1.5', '3.14159265358979', '0.1', '0.3', '1e3', '', '7.' + '0' * 14, '123456789.012345']
LSTARTS = ['Sat Nov 29 10:00:00 2026', 'Mon Dec  1 09:05:07 2026', 'Tue  Jan  2   03:04:05   2027', ' ', '\r', 'x',
           'x\ry', 'a b', 'ünïcödé  날짜 😀', ' ', 'a  b', '\t', 'Sat\tNov\v 1', 'a ', 'é　é',
           '\r\r', ' \r', 'Thu Jan  1 00:00:00 1970', '😀']
TRAILS = ['', '', ' ', '\r', '  \r', ' ', '\t \r\r', ' ', '　', ' x']


def ps_line(r):
    f = [r.choice(['', '', ' ', '  ', '\t', ' ']), r.choice(NUMS[:7]) if r.random() < 0.85 else r.choice(NUMS)]
    for kind in ('n', 'n', 'c', 'n'):
        f.append(r.choice(WS[:4]) if r.random() < 0.85 else r.choice(WS))
        if kind == 'c':
            f.append(r.choice(CPUS[:10]) if r.random() < 0.7 else r.choice(CPUS))
        else:
            f.append(r.choice(NUMS[:7]) if r.random() < 0.85 else r.choice(NUMS))
    f.append(r.choice(WS[:4]) if r.random() < 0.85 else r.choice(WS))
    f.append(r.choice(LSTARTS))
    f.append(r.choice(TRAILS))
    if r.random() < 0.08:
        del f[r.randrange(len(f))]
    return ''.join(f)


TICKS = ['0', '621355968000000000', '621355968000000001', '621355968000005000', '621355968000004999',
         '621355968000014999', '639000000000000000', '639012345678915000', '639012345678925000', '999999999999999999',
         '1' * 19, '12', '', '9' * 18]
WCPU = [None, '', '0', '5', '1500', '9' * 15, '9' * 16, 'x']


def win_line(r):
    f = [r.choice(['', '', ' ', '\t', ' '])]
    f += [r.choice(NUMS[:7]) if r.random() < 0.9 else r.choice(NUMS), ',']
    f += [r.choice(NUMS[:7]) if r.random() < 0.9 else r.choice(NUMS), ',']
    f += [r.choice(NUMS[:7]) if r.random() < 0.9 else r.choice(NUMS), ',']
    f.append(r.choice(TICKS) if r.random() < 0.6 else str(r.randint(621355968000000000, 650000000000000000)))
    cpu = r.choice(WCPU)
    if cpu is not None:
        f += [',', cpu]
    f.append(r.choice(['', '', '\r', ' ', ' \r', ' ', 'x', '　']))
    return ''.join(f)


TOKENS = ['0', '1834', '917', '98123', '-1', '+5', '1e3', '0x1f', '.5', '5.', 'Infinity', '9' * 15, '9' * 16, '١',
          '00012', '18446744073709551615', '']


def stat_text(r):
    name = r.choice(['bash', 'Web Content (pid) x', 'a) b', 'x)', '', '😀', 'é', 'sp ace'])
    after = r.choice([' ', ' ', ' ', '😀', 'é', '', 'x', '\t', '  '])
    n = r.choice([18, 19, 20, 21, 25, 50, 51]) if r.random() < 0.5 else r.randint(0, 55)
    toks = ['S'] + [str(r.randint(0, 99999)) for _ in range(n)]
    for k in (11, 12, 19):
        if k < len(toks) and r.random() < 0.5:
            toks[k] = r.choice(TOKENS)
    sep = [r.choice(WS[:4]) if r.random() < 0.9 else r.choice(WS) for _ in toks]
    body = ''.join(s + t for s, t in zip(sep, toks))[1:]
    tail = r.choice(['', '\n', ' \n', ' ', '　\n'])
    lead = r.choice(['12345 (', '1 (', '(', ''])
    return lead + name + ')' + after + body + tail if r.random() < 0.95 else name + body


def rows(r):
    n = r.choice([0, 1, 2, 3, 5, 8, 13]) if r.random() < 0.7 else r.randint(14, 60)
    span = max(1, r.choice([2, 4, n, 2 * n]))
    pids = [r.randint(0, span) for _ in range(n)]
    ppids = [r.choice(pids) if pids and r.random() < 0.7 else r.randint(0, span) for _ in range(n)]
    for i in range(n):
        if r.random() < 0.05:
            ppids[i] = pids[i]
    starts = [r.randint(0, 20) for _ in range(n)]
    has = [int(r.random() < 0.8) for _ in range(n)]
    return pids, ppids, starts, has


def tree_pins():
    out = []
    # a chain, a fan, a cycle, a self parent, a reused pid (later start), duplicates (the last row wins in byPid)
    out.append(([1, 2, 3, 4], [0, 1, 2, 3], [1, 2, 3, 4], [1, 1, 1, 1]))
    out.append(([1, 2, 3, 4, 5], [0, 1, 1, 1, 2], [5, 5, 5, 5, 5], [1, 1, 1, 1, 1]))
    out.append(([1, 2, 3], [3, 1, 2], [0, 0, 0], [1, 1, 1]))
    out.append(([1, 1, 2], [1, 0, 1], [0, 0, 0], [1, 1, 1]))
    out.append(([1, 2, 3], [0, 1, 2], [10, 5, 20], [1, 1, 1]))
    out.append(([1, 2, 3], [0, 1, 2], [10, 5, 20], [1, 0, 1]))
    out.append(([1, 2, 1, 3], [0, 1, 9, 1], [1, 2, 3, 4], [1, 1, 1, 1]))
    out.append(([], [], [], []))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'M'}]
    pins_n = ['', ' ', 'a', '  a  b  ', 'Sat Nov  1 10:00:00 2026', '\ta\nb\rc\vd\fe', ' a ', 'a b',
              '　', '﻿x', 'x y', 'é  😀', '\r\n']
    cases += [{'p': 'N', 'text': one(t)} for t in pins_n]
    cases += [{'p': 'S', 'text': one(t)} for t in [
        '', '\n', '  1 0 1 0.0 4 Sat Nov 29 10:00:00 2026', '1 0 1 0.0 4 x\n2 1 1 1.5 8 y\r\n', '1 0 1 0.0 4  ',
        '1 0 1 0.0 4 \r', '1 0 1 0.0 4 \r\r', '1 0 1 0.0 4 \t\r', '1 0 1 0.0 4 a\rb', '1 0 1 0.0 4 a b',
        '1 0 1 1.2.3 4 x', '1 0 1 . 4 x', '9' * 15 + ' 0 1 0 4 x', '9' * 16 + ' 0 1 0 4 x', '1 0 1 0 ' + '9' * 15 + ' x',
        '1 0 1 ' + '1' * 16 + ' 4 x', '1 0 1 0.' + '0' * 14 + '1 4 x', '1 0 1 0 4 x', '1 0 1 0 4 x',
        '1 0 1 0 4 x ', '1 0 1 0 4  ', '1 0 1 0 4 x 　 ']]
    cases += [{'p': 'W', 'text': one(t)} for t in [
        '', '1,0,4096,0', '1,0,4096,621355968000000000', '1,0,4096,621355968000000001,', '1,0,4096,621355968000005000,5',
        '1,0,4096,621355968000004999,0\r\n2,1,8,639000000000000000,12', ' 1,0,4096,' + '9' * 18 + ',7 ',
        '1,0,4096,' + '1' * 19, '1,0,4096,1,' + '9' * 16, '1,0,4096,1,' + '9' * 15, '1,0,4096,1,x', ' 1,0,4,1',
        '1,0,4,1 ', '1,0,4,1　', '9' * 15 + ',' + '9' * 15 + ',' + '9' * 15 + ',1', '9' * 16 + ',0,4,1']]
    base = '1 (x) S ' + ' '.join(str(k) for k in range(2, 52))
    cases += [{'p': 'T', 'text': one(t)} for t in [
        '', 'no paren', base, base.replace(' 13 ', ' -1 '), base.replace(' 21 ', ' 1e3 '), base.replace(' 14 ', ' +5 '),
        '1 (x) S ' + ' '.join(['1'] * 19), '1 (x) S ' + ' '.join(['1'] * 20), '1 (a) b) S ' + ' '.join(['7'] * 20),
        '1 (x)😀S ' + ' '.join(['3'] * 20), '1 (x)é' + ' '.join(['3'] * 21), '1 (x) S ' + ' '.join(['3'] * 20),
        '1 (x) S ' + ' '.join(['3'] * 20), '1 (x)', '1 (x) ', base.replace(' 13 ', ' ' + '9' * 16 + ' '),
        base.replace(' 13 ', ' ' + '9' * 15 + ' ')]]
    for pids, ppids, starts, has in tree_pins():
        cases.append({'p': 'I', 'pids': pids, 'ppids': ppids})
        for root in (set(pids) | {99}):
            cases.append({'p': 'U', 'root': root, 'pids': pids, 'ppids': ppids, 'starts': starts, 'has': has})
    for _ in range(args.random):
        k = r.random()
        if k < 0.08:
            t = ''.join(r.choice(WS + ['a', 'b', 'é', '😀', '\n', 'x y']) for _ in range(r.randint(0, 20)))
            cases.append({'p': 'N', 'text': one(t)})
        elif k < 0.38:
            lines = [ps_line(r) for _ in range(r.choice([1, 2, 3, 6]))]
            cases.append({'p': 'S', 'text': one(r.choice(['\n', '\r\n', '\n\n']).join(lines) + r.choice(['', '\n']))})
        elif k < 0.6:
            lines = [win_line(r) for _ in range(r.choice([1, 2, 4]))]
            cases.append({'p': 'W', 'text': one(r.choice(['\n', '\r\n']).join(lines) + r.choice(['', '\r\n']))})
        elif k < 0.8:
            cases.append({'p': 'T', 'text': one(stat_text(r))})
        elif k < 0.88:
            pids, ppids, _, _ = rows(r)
            cases.append({'p': 'I', 'pids': pids, 'ppids': ppids})
        else:
            pids, ppids, starts, has = rows(r)
            root = r.choice(pids) if pids and r.random() < 0.85 else r.randint(0, 9)
            cases.append({'p': 'U', 'root': root, 'pids': pids, 'ppids': ppids, 'starts': starts, 'has': has})
    return cases


def nums(v):
    return [str(len(v))] + [str(x) for x in v]


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p in 'NSWT':
        t.append(cs['text'])
    elif p == 'I':
        t += nums(cs['pids']) + nums(cs['ppids'])
    elif p == 'U':
        t += [str(cs['root'])] + nums(cs['pids']) + nums(cs['ppids']) + nums(cs['starts']) + nums(cs['has'])
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = '''impl Plain<Vec<i64>> for sol::pruv_owned::PruvOwned<i64> { fn plain(self) -> Vec<i64> { self.as_slice().to_vec() } }
impl Plain<Vec<bool>> for sol::pruv_owned::PruvOwned<bool> { fn plain(self) -> Vec<bool> { self.as_slice().to_vec() } }
impl Plain<String> for sol::pruv_owned::PruvOwned<u8> { fn plain(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }'''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'procrows', str(out))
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


# the KD rows a case kind can show when lair.ts and spec.ts differ
KD_OF = {'N': 'KD-1', 'S': 'KD-1/KD-3', 'W': 'KD-1/KD-3/KD-4', 'T': 'KD-1/KD-5'}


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
            kd.append(KD_OF.get(cs['p'], '?'))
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
    ('ticks_epoch', '{\n  return 621355968000000000;', '{\n  return 621355968000000001;'),
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('norm_space', 's = string_push_str(move s, " ");', 's = string_push_str(move s, "  ");'),
    ('ps_digits15', 'if e == at || e - at > 15 {', 'if e == at || e - at > 16 {'),
    ('cpu_dots', 'if dots > 1 || digits == 0 {', 'if dots > 2 || digits == 0 {'),
    ('cpu_scale', 'if dots > 0 {\n        scale = scale * 10;', 'if dots > 1 {\n        scale = scale * 10;'),
    ('ps_cr', 'if b[k] == 13 || is_separator_at(b, k, hi) {', 'if is_separator_at(b, k, hi) {'),
    ('ps_sep', '(b[k + 2] == 168 || b[k + 2] == 169)', '(b[k + 2] == 168)'),
    ('ps_ws_only', 'while j > m && b[j] == 13', 'while j > m && b[j] == 14'),
    ('ps_rss', 'line.rss * 1024', 'line.rss * 1000'),
    ('win_round', 'start = (ticks - epoch + 5000) / 10000;', 'start = (ticks - epoch + 4999) / 10000;'),
    ('win_gt', 'start_has: ticks > epoch,', 'start_has: ticks >= epoch,'),
    ('win_ticks18', 'if t == r || t - r > 18 {', 'if t == r || t - r > 19 {'),
    ('win_cpu_has', 'cpu_has: v > u,', 'cpu_has: v >= u,'),
    ('stat_skip', 'if lead < 128 || lead >= 240 {\n      from = from + 1;', 'if lead < 128 || lead >= 240 {\n      from = from + 2;'),
    ('stat_tok', '    } else if tok == 12 {', '    } else if tok == 13 {'),
    ('stat_len', 'if to == from || to - from > 15 {', 'if to == from || to - from > 16 {'),
    ('child_self', 'if pids[r] != ppids[r] {', 'if pids[r] != ppids[r] || r == 0 {'),
    ('tree_start', 'starts[child] < starts[parent]', 'starts[child] <= starts[parent]'),
    ('tree_row', 'by_pid = map_insert::<i64, i64>(move by_pid, pids[r], r);',
     'by_pid = map_insert::<i64, i64>(move by_pid, pids[r], n - 1 - r);'),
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
        rows_ = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows_[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows_.items():
            if lane.endswith('_pruv'):
                h = rows_[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
