"""LMAP-AM runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both: a `Vec<CommandAllow>` of String-field records is an
entry parameter and result on both back ends; the `{ items, removed }` / `{ items, total, nextOffset? }` results are
per-field entries, LMAPAH-G1 shape); mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/cmdallows.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT. The shared
# file gives the three limits and the two types (its type-only imports are left out: Node strips the types); the
# backend file is lines 8-58 (imports at 3-6 left out, validCommandAllow / readCommandAllows not ported).
SHARED = 'src/shared/requests/command-allows.ts'
BACKEND = 'src/backend/command-allows.ts'
PIECES = [
    (SHARED, r'''/** 대화마다 둘 수 있는 허용 명령 수. 넘으면 가장 오래된 것부터 뺀다. */
export const COMMAND_ALLOWS_MAX = 50;

/** 허용 목록에 넣을 수 있는 명령의 길이 상한(글자 수). 넘는 명령은 승인 카드에 계속 허용 표지를 붙이지 않는다. */
export const COMMAND_ALLOW_COMMAND_MAX = 4000;

/** 목록 읽기 한 쪽의 항목 수. */
export const COMMAND_ALLOWS_PAGE = 20;'''),
    (SHARED, r'''export interface CommandAllow {
  id: string;
  engine: EngineId;
  tool: (typeof COMMAND_ALLOW_TOOLS)[number];
  command: string;
  cwd: string;
  at: string;
  from?: AnsweredFrom;
}'''),
    (SHARED, r'''export interface CommandAllowList {
  items: CommandAllow[];
  total: number;
  nextOffset?: number;
}'''),
    (BACKEND, r'''/** 허용 키. 항목에서 id·at·from 을 뺀 부분이다. */
export type CommandAllowKey = Pick<CommandAllow, 'engine' | 'tool' | 'command' | 'cwd'>;

/** 두 키가 글자 그대로 같은가. */
export function sameCommandAllowKey(a: CommandAllowKey, b: CommandAllowKey): boolean {
  return a.engine === b.engine && a.tool === b.tool && a.command === b.command && a.cwd === b.cwd;
}

/** 어댑터가 승인 요청에 싣는 명령이 원문 그대로이고 길이 상한 이하인가(가림·자르기가 있으면 거짓). 참일 때만 repeat 표지를 붙인다. */
export function repeatableCommand(shown: string, original: string): boolean {
  return shown === original && shown.length > 0 && shown.length <= COMMAND_ALLOW_COMMAND_MAX;
}

/** 키가 목록에 있는가. */
export function findCommandAllow(list: readonly CommandAllow[] | undefined, key: CommandAllowKey): CommandAllow | undefined {
  return list?.find(item => sameCommandAllowKey(item, key));
}

/**
 * 항목을 더한 새 목록. 같은 키가 이미 있으면 at·from 만 갱신하고(자리와 id 는 그대로) 아니면 끝에 붙인다.
 * 상한(COMMAND_ALLOWS_MAX)을 넘으면 at 이 가장 오래된 것부터 뺀다. 인자 목록은 바꾸지 않는다.
 */
export function addCommandAllow(list: readonly CommandAllow[] | undefined, next: CommandAllow): CommandAllow[] {
  const items = (list ?? []).map(item => ({ ...item }));
  const same = items.find(item => sameCommandAllowKey(item, next));
  if (same) {
    same.at = next.at;
    if (next.from) same.from = next.from; else delete same.from;
  } else items.push({ ...next });
  while (items.length > COMMAND_ALLOWS_MAX) {
    let oldest = 0;
    items.forEach((item, index) => { if (item.at < items[oldest].at) oldest = index; });
    items.splice(oldest, 1);
  }
  return items;
}

/** id 로 뺀 새 목록. 없는 id 면 removed 가 거짓이다. 인자 목록은 바꾸지 않는다. */
export function removeCommandAllow(list: readonly CommandAllow[] | undefined, allowId: string): { items: CommandAllow[]; removed: boolean } {
  const items = (list ?? []).filter(item => item.id !== allowId);
  return { items, removed: items.length !== (list ?? []).length };
}

/** 목록 한 쪽(offset 부터 COMMAND_ALLOWS_PAGE 개). 더 있으면 nextOffset 이 있다. offset 이 안 맞으면 처음부터다. */
export function commandAllowPage(list: readonly CommandAllow[] | undefined, offset: unknown): CommandAllowList {
  const all = list ?? [];
  const from = typeof offset === 'number' && Number.isSafeInteger(offset) && offset > 0 ? offset : 0;
  const items = all.slice(from, from + COMMAND_ALLOWS_PAGE).map(item => ({ ...item }));
  const end = from + items.length;
  return { items, total: all.length, ...(end < all.length ? { nextOffset: end } : {}) };
}'''),
]
# spec.ts: the port's rule (README KD-1): the oldest `at` by UTF-8 bytes, where JS `<` compares UTF-16 units.
SPEC_EDITS = [
    ('if (item.at < items[oldest].at) oldest = index;',
     'if (Buffer.compare(Buffer.from(item.at), Buffer.from(items[oldest].at)) < 0) oldest = index;'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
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
    s = '\n\n'.join(w for _, w in PIECES) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- the limits (LMAP-N form: the TS literals against the ports)
def check_limits():
    want = dict(re.findall(r'export const (COMMAND_\w+) = (\d+);', PIECES[0][1]))
    ok = True
    for name, src in (('root.pruv', ROOT.read_text()), ('hand', HAND.read_text())):
        got = dict(re.findall(r'pub const (COMMAND_\w+): i64 = (\d+);', src))
        if got != want:
            print(f'LIMITS MISMATCH {name}: {got} != {want}'); ok = False
    print(f"limits: {', '.join(f'{k} {v}' for k, v in want.items())}; root.pruv and hand {'match' if ok else 'DIFFER'}")
    return not ok


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


ENGINES = ['codex', 'claude', 'grok', '', 'Codex', 'codex ']
TOOLS = ['bash', 'powershell', 'exec', '']
COMMANDS = ['ls', 'ls ', 'npm test', '', '한글 명령', 'echo 😀', 'git status && git diff', 'é', 'é']
CWDS = ['/a', '/a/', '', '/Users/x/프로젝트', '/A']
# `at` values: ISO times, equal pairs, prefixes, and the KD-1 pair (U+E000 sorts after U+1F600 by UTF-16 units, before
# it by UTF-8 bytes)
ATS = ['2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.001Z', '2026-12-02T09:30:00.000Z', '2026-12-01', '', 'z',
       '2026-12-01T00:00:00.000Z ', '', '😀', 'a', 'a😀', '￿', '\U00010000']
IDS = ['a1', 'a2', 'a3', 'b', '', 'id-😀']


def item(id, engine='codex', tool='bash', command='ls', cwd='/a', at='2026-12-01T00:00:00.000Z', frm=0):
    return [hx(id), hx(engine), hx(tool), hx(command), hx(cwd), hx(at), frm]


def numbered(n, at=lambda k: f'2026-12-01T00:00:{k % 60:02d}.{k:03d}Z', frm=lambda k: k % 3):
    return [item(f'id{k}', command=f'cmd {k}', at=at(k), frm=frm(k)) for k in range(n)]


def r_item(r):
    return item(r.choice(IDS), r.choice(ENGINES[:3]) if r.random() < 0.8 else r.choice(ENGINES), r.choice(TOOLS),
                r.choice(COMMANDS), r.choice(CWDS), r.choice(ATS), r.randrange(3))


def r_list(r):
    k = r.random()
    if k < 0.5:
        return [r_item(r) for _ in range(r.randint(0, 6))]
    if k < 0.8:
        return numbered(r.choice([19, 20, 21, 40, 41, 49, 50]))
    return numbered(r.choice([49, 50, 51, 53]), at=lambda _: r.choice(ATS), frm=lambda _: r.randrange(3))


def key_of(it):
    return it[1:5]


# commandAllowPage offsets as the case writes them (judge.mjs `offset`)
OFFS = ['u', 'null', 's:5', 's:', 'b:true', 'n:0', 'n:-1', 'n:1', 'n:19', 'n:20', 'n:21', 'n:40', 'n:1.5', 'n:0.5',
        'n:NaN', 'n:Infinity', 'n:-Infinity', 'n:-0', 'n:9007199254740991', 'n:9007199254740992', 'n:-9007199254740991',
        'n:-9007199254740992', 'n:1e300', 'n:-1e300', 'n:1e-300', 'n:20.000000000000004', 'n:2', 'n:49', 'n:50', 'n:51']


def off_args(o):
    """the harness's (is_int, offset): Number.isInteger and the value (saturated to i64; a non-integer passes its
    truncation, so the is_int test matters); a non-number is (false, 0)"""
    if not o.startswith('n:'):
        return 0, 0
    v = float(o[2:])
    if math.isnan(v):
        return 0, 0
    if math.isinf(v):
        return 0, (2 ** 63 - 1) if v > 0 else -2 ** 63
    t = max(-2 ** 63, min(2 ** 63 - 1, int(v)))
    return (1 if v == int(v) else 0), t


def k_pins():
    base = ['codex', 'bash', 'ls -la', '/a']
    out = [(base, base), (['', '', '', ''], ['', '', '', ''])]
    for i, alt in enumerate(['Codex', 'Bash', 'ls -la ', '/a/']):
        b = list(base)
        b[i] = alt
        out += [(base, b), (b, base)]
    out += [(['codex', 'bash', 'é', '/a'], ['codex', 'bash', 'é', '/a']),
            (['codex', 'bash', 'ab', '/a'], ['codex', 'bash', 'a', 'b/a'])]
    return out


R_PINS = [('', ''), ('a', 'a'), ('a', 'b'), ('a', ''), ('', 'a'), ('x' * 4000, 'x' * 4000), ('x' * 4001, 'x' * 4001),
          ('😀' * 2000, '😀' * 2000), ('😀' * 2000 + 'a', '😀' * 2000 + 'a'), ('설' * 4000, '설' * 4000),
          ('설' * 4001, '설' * 4001), ('x' * 3999 + '😀', 'x' * 3999 + '😀'), ('x' * 3998 + '😀', 'x' * 3998 + '😀'),
          ('x' * 3999, 'x' * 3999), ('x' * 4000, 'x' * 3999 + 'y'), ('é', 'é'), ('ls ', 'ls')]


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'K', 'a': [hx(x) for x in a], 'b': [hx(x) for x in b]} for a, b in k_pins()]
    cases += [{'p': 'R', 's': hx(s), 'o': hx(o)} for s, o in R_PINS]
    two = [item('a1'), item('a2', cwd='/b'), item('a3', cwd='/b', at='x')]
    for lst, k, undef in [([], key_of(item('x')), True), ([], key_of(item('x')), False), (two, key_of(two[0]), False),
                          (two, key_of(two[1]), False), (two, key_of(item('z', cwd='/c')), False),
                          (numbered(50), key_of(numbered(50)[49]), False)]:
        cases.append({'p': 'F', 'list': lst, 'k': k, 'undef': undef})
    full = numbered(50)
    adds = [([], item('n'), True), ([], item('n', frm=2), False), (two, item('n', at='late', frm=1), False),
            (two, item('n', cwd='/b', at='late', frm=1), False), (two, item('n', cwd='/b', at='late', frm=0), False),
            ([item('a1', frm=2)], item('n', at='late', frm=0), False), (numbered(49), item('n'), False),
            (full, item('n', at='0'), False), (full, item('n', at='9'), False), (full, item('n', at=''), False),
            (full, item('n', command='cmd 7', at='9'), False), (numbered(53), item('n', at='9'), False),
            (numbered(50, at=lambda _: 'same'), item('n', at='same'), False),
            (numbered(50, at=lambda k: '😀' if k == 3 else '' if k == 7 else 'z'), item('n', at='z'), False),
            (numbered(50, at=lambda k: '' if k == 3 else '😀' if k == 7 else 'z'), item('n', at='z'), False),
            (numbered(50, at=lambda k: 'a￿' if k == 3 else 'a\U00010000' if k == 7 else 'z'), item('n', at='z'), False),
            ([item('a1'), item('a2')], item('n', at='late', frm=2), False)]
    for lst, nxt, undef in adds:
        cases.append({'p': 'A', 'list': lst, 'next': nxt, 'undef': undef})
    dup = [item('a1'), item('a2'), item('a1', cwd='/b')]
    for lst, id, undef in [([], 'a1', True), ([], '', False), (dup, 'a1', False), (dup, 'a2', False), (dup, 'zz', False),
                           (dup, '', False), ([item('')], '', False), (full, 'id49', False)]:
        cases.append({'p': 'X', 'list': lst, 'id': hx(id), 'undef': undef})
    for n in [0, 1, 20, 21, 40, 41, 50]:
        for o in OFFS:
            cases.append({'p': 'G', 'list': numbered(n), 'off': o, 'undef': False})
    cases += [{'p': 'G', 'list': [], 'off': o, 'undef': True} for o in ('u', 'n:5')]
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            a = [r.choice(ENGINES), r.choice(TOOLS), r.choice(COMMANDS), r.choice(CWDS)]
            b = list(a) if r.random() < 0.5 else [r.choice(ENGINES), r.choice(TOOLS), r.choice(COMMANDS), r.choice(CWDS)]
            if r.random() < 0.3:
                b[r.randrange(4)] = r.choice([ENGINES, TOOLS, COMMANDS, CWDS][r.randrange(4)])
            cases.append({'p': 'K', 'a': [hx(x) for x in a], 'b': [hx(x) for x in b]})
        elif k < 0.25:
            s = ''.join(r.choice(['x', '설', '😀', ' ', 'ab' * 50]) for _ in range(r.randint(0, 8)))
            if r.random() < 0.3:
                s = r.choice(['x', '설', '😀']) * r.choice([1333, 2000, 3999, 4000, 4001])
            o = s if r.random() < 0.8 else s + r.choice(['', 'x', ' '])
            cases.append({'p': 'R', 's': hx(s), 'o': hx(o)})
        elif k < 0.4:
            lst = r_list(r)
            kk = key_of(r.choice(lst)) if lst and r.random() < 0.6 else key_of(r_item(r))
            cases.append({'p': 'F', 'list': lst, 'k': kk, 'undef': not lst and r.random() < 0.5})
        elif k < 0.7:
            lst = r_list(r)
            nxt = r_item(r)
            if lst and r.random() < 0.4:
                nxt[1:5] = key_of(r.choice(lst))
            cases.append({'p': 'A', 'list': lst, 'next': nxt, 'undef': not lst and r.random() < 0.5})
        elif k < 0.85:
            lst = r_list(r)
            id = r.choice(lst)[0] if lst and r.random() < 0.6 else hx(r.choice(IDS + ['id3', 'id49']))
            cases.append({'p': 'X', 'list': lst, 'id': id, 'undef': not lst and r.random() < 0.5})
        else:
            lst = r_list(r)
            o = r.choice(OFFS) if r.random() < 0.6 else f'n:{r.randint(-3, len(lst) + 3)}'
            cases.append({'p': 'G', 'list': lst, 'off': o, 'undef': not lst and r.random() < 0.5})
    return cases


def toks_list(lst):
    return [str(len(lst))] + [str(x) if isinstance(x, int) else (x or '-') for it in lst for x in it]


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'K':
        t += cs['a'] + cs['b']
    elif p == 'R':
        t += [cs['s'], cs['o']]
    elif p == 'F':
        t += toks_list(cs['list']) + cs['k']
    elif p == 'A':
        t += toks_list(cs['list']) + cs['next'][:6] + [str(cs['next'][6])]
    elif p == 'X':
        t += toks_list(cs['list']) + [cs['id']]
    else:
        t += toks_list(cs['list']) + [str(x) for x in off_args(cs['off'])]
    return ' '.join(x or '-' for x in t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


GLUE_RUST = '''type SolList = Vec<sol::CommandAllow>;
impl AllowList for SolList {
    fn build(items: &[Item]) -> Self {
        items.iter().map(|i| sol::CommandAllow { id: i.id.clone(), engine: i.engine.clone(), tool: i.tool.clone(),
            command: i.command.clone(), cwd: i.cwd.clone(), at: i.at.clone(), from: i.from }).collect()
    }
    fn show(&self) -> String {
        "L".to_string() + &self.iter().map(|a| show_item([a.id.as_bytes(), a.engine.as_bytes(), a.tool.as_bytes(),
            a.command.as_bytes(), a.cwd.as_bytes(), a.at.as_bytes()], a.from)).collect::<Vec<_>>().join(";")
    }
    fn n(&self) -> usize { self.len() }
}'''
GLUE_LLVM = '''type SolList = sol::pruv_owned::PruvOwned<sol::pruv_elements::CommandAllow>;
fn owned(s: &str) -> sol::pruv_owned::PruvOwned<u8> { sol::pruv_owned::PruvOwned::from_slice(s.as_bytes()) }
impl AllowList for SolList {
    fn build(items: &[Item]) -> Self {
        let mut l = sol::pruv_owned::PruvOwned::with_capacity(items.len());
        for i in items {
            l.push(sol::pruv_elements::CommandAllow { id: owned(&i.id), engine: owned(&i.engine), tool: owned(&i.tool),
                command: owned(&i.command), cwd: owned(&i.cwd), at: owned(&i.at), from: i.from });
        }
        l
    }
    fn show(&self) -> String {
        "L".to_string() + &self.as_slice().iter().map(|a| show_item([a.id.as_slice(), a.engine.as_slice(), a.tool.as_slice(),
            a.command.as_slice(), a.cwd.as_slice(), a.at.as_slice()], a.from)).collect::<Vec<_>>().join(";")
    }
    fn n(&self) -> usize { self.len() }
}'''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'cmdallows', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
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
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('max_50', 'pub const COMMAND_ALLOWS_MAX: i64 = 50;', 'pub const COMMAND_ALLOWS_MAX: i64 = 49;'),
    ('cmd_4000', 'pub const COMMAND_ALLOW_COMMAND_MAX: i64 = 4000;', 'pub const COMMAND_ALLOW_COMMAND_MAX: i64 = 4001;'),
    ('page_20', 'pub const COMMAND_ALLOWS_PAGE: i64 = 20;', 'pub const COMMAND_ALLOWS_PAGE: i64 = 21;'),
    ('safe_max', 'pub const SAFE_MAX: i64 = 9007199254740991;', 'pub const SAFE_MAX: i64 = 9007199254740992;'),
    ('key_tool', 'string_eq(a_tool, b_tool)', 'string_eq(a_tool, a_tool)'),
    ('key_cwd', '\n    && string_eq(a_cwd, b_cwd);', '\n    && string_eq(a_cwd, a_cwd);'),
    ('key_command', 'string_eq(a_command, b_command)', 'string_eq(a_engine, b_engine)'),
    ('utf16_astral', 'if c >= 240 {\n      units = units + 2;', 'if c >= 240 {\n      units = units + 1;'),
    ('utf16_cont', '} else if c < 128 || c >= 192 {', '} else if c < 128 || c >= 128 {'),
    ('repeat_le', 'units <= COMMAND_ALLOW_COMMAND_MAX;', 'units < COMMAND_ALLOW_COMMAND_MAX;'),
    ('repeat_pos', 'string_eq(shown, original) && units > 0', 'string_eq(shown, original) && units >= 0'),
    ('repeat_eq', 'return string_eq(shown, original) && units > 0', 'return string_eq(shown, shown) && units > 0'),
    ('find_none', '    i = i + 1;\n  }\n  return -1;', '    i = i + 1;\n  }\n  return 0 - len(list) + len(list);'),
    ('add_same_at', 'copy_allow(vec_get::<CommandAllow>(list, k), at, from)',
     'copy_allow(vec_get::<CommandAllow>(list, k), vec_get::<CommandAllow>(list, k).at, from)'),
    ('add_same_from', 'copy_allow(vec_get::<CommandAllow>(list, k), at, from)',
     'copy_allow(vec_get::<CommandAllow>(list, k), at, vec_get::<CommandAllow>(list, k).from)'),
    ('add_push', '  if same < 0 {\n    items = vec_push', '  if same < 1 {\n    items = vec_push'),
    ('evict_dir', 'return str_cmp(a, b) < 0;', 'return str_cmp(a, b) > 0;'),
    # `at_less` is `str_cmp(a, b) < 0` since LG-STRORD; `<= 0` mutates the tie rule (equal `at`: the later item is oldest).
    ('evict_tie', 'return str_cmp(a, b) < 0;', 'return str_cmp(a, b) <= 0;'),
    ('evict_start', 'let mut i: i64 = 1;', 'let mut i: i64 = 2;'),
    ('evict_drain', 'vec_drain::<CommandAllow>(inout items, oldest, oldest + 1);', 'vec_drain::<CommandAllow>(inout items, 0, 1);'),
    ('remove_field', '!string_eq(vec_get::<CommandAllow>(list, k).id, allow_id)', '!string_eq(vec_get::<CommandAllow>(list, k).cwd, allow_id)'),
    ('removed_flag', 'let removed: bool = len(items) != len(list);', 'let removed: bool = len(items) == len(list);'),
    ('page_safe', 'offset <= SAFE_MAX && offset > 0', 'offset < SAFE_MAX && offset > 0'),
    ('page_pos', 'offset <= SAFE_MAX && offset > 0 {', 'offset <= SAFE_MAX && offset > 1 {'),
    ('page_isint', 'if is_int && offset <= SAFE_MAX', 'if offset <= SAFE_MAX'),
    ('page_total', 'total: n, next_offset', 'total: n + 1, next_offset'),
    ('page_bound', 'while k < n && k < from + COMMAND_ALLOWS_PAGE', 'while k < n && k <= from + COMMAND_ALLOWS_PAGE'),
    ('page_next', '  if end < n {\n    next_offset = end;', '  if end <= n {\n    next_offset = end;'),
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


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_limits()
failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
