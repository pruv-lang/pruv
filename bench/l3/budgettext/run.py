"""LMAP-CR runner: generated cases (boundaries + random) judged by Node on the Lair source at 17101ad5, hand Rust and
Pruv compared on rs/rust and rs/llvm; the structure diff of root.pruv against hand/budgettext.rs; mutants of root.pruv;
a smoke perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '17101ad5'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf n (calls) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the LINES files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
WIRE_MARK = '// ---------------------------------------------------------------- WIRE'

# The exact source lines judged (each block asserted to occur once in its file at LAIR_COMMIT), in order. The judge
# copy is these blocks joined; Node strips the types and runs them as written. The card table inside BUDGET_TEXT rides
# along but is not ported or judged.
LINES = [
    ('src/shared/schedule-lists.ts',
     "export const BUDGET_COUNTERS = ['time', 'delegations', 'commands', 'reviews', 'checks'] as const;"),
    ('src/shared/request-budget.ts',
     "export const BUDGET_COUNT_KEYS = ['delegations', 'commands', 'reviews', 'checks'] as const;"),
    ('src/shared/request-budget.ts',
     'export const DEFAULT_BUDGET: BudgetLimits = { timeMinutes: 120, delegations: 24, commands: 3, reviews: 2, checks: 1 };'),
    ('src/shared/engine-text.ts',
     'export function engineText<T>(entry: EngineTextEntry<T>, language: EngineLanguage): T {' '\n'
     '  const value = entry[language] ?? entry.ko ?? entry.keep;' '\n'
     "  if (value === undefined) throw new Error('엔진 글 항목에 값이 없어.');" '\n'
     '  return value;' '\n'
     '}'),
    ('src/backend/request-budget.ts',
     'const COUNTER_NAME: Record<BudgetCounter, EngineTextEntry<string>> = {' '\n'
     "  time: { ko: /* i18n-keep: 모델에게만 가는 거절 글의 항목 이름 */ '시간', en: 'time' }," '\n'
     "  delegations: { ko: /* i18n-keep: 모델에게만 가는 거절 글의 항목 이름 */ '위임', en: 'delegations' }," '\n'
     "  commands: { ko: /* i18n-keep: 모델에게만 가는 거절 글의 항목 이름 */ '빌드·명령', en: 'commands' }," '\n'
     "  reviews: { ko: /* i18n-keep: 모델에게만 가는 거절 글의 항목 이름 */ '감사', en: 'reviews' }," '\n'
     "  checks: { ko: /* i18n-keep: 모델에게만 가는 거절 글의 항목 이름 */ '실제 확인', en: 'checks' }," '\n'
     '};' '\n'
     'const BUDGET_TEXT = {' '\n'
     '  refusal: {' '\n'
     '    ko: (counter: string, amount: string) => /* i18n-keep: 모델에게만 가는 한도 거절 글 */ `예산 한도(${counter} ${amount})에 닿아 사용자가 늘리거나 끝내기를 고를 때까지 멈춘다. 새 위임·명령을 시도하지 않고 지금까지 결과와 확인하지 못한 것만 짧게 보고한다.`,' '\n'
     '    en: (counter: string, amount: string) => `The request budget limit (${counter} ${amount}) was reached, so work is paused until the user extends it or ends it. Do not try new delegations or commands; briefly report the results so far and what you could not verify.`,' '\n'
     '  } as EngineTextEntry<(counter: string, amount: string) => string>,' '\n'
     '  continueText: {' '\n'
     '    ko: (counter: string, amount: string) => /* i18n-keep: 모델에게만 가는 이어 가기 글 */ `사용자가 예산 한도(${counter} ${amount})를 늘렸다. 앞서 끊긴 도구 호출은 사용자 중단이 아니라 이 예산 한도에 닿아 앱이 멈춘 것이다. 멈춘 지점에서 이어 간다.`,' '\n'
     '    en: (counter: string, amount: string) => `The user raised the request budget limit (${counter} ${amount}). The tool call that was cut off earlier was stopped by the app at this budget limit, not by the user. Continue from where you stopped.`,' '\n'
     '  } as EngineTextEntry<(counter: string, amount: string) => string>,' '\n'
     '  cardMissing: {' '\n'
     '    ko: /* i18n-keep: 모델에게만 가는 작업 카드 요구 글 */ \'위임 전에 work_card 도구로 산출물과 완료 조건을 먼저 적는다. 예: work_card {deliverable: "조사 결과 표 한 장", done: ["항목마다 근거 파일:줄"]}. 적은 뒤 같은 위임을 다시 부른다.\',' '\n'
     '    en: \'Before delegating, write the deliverable and the done conditions with the work_card tool. Example: work_card {deliverable: "one results table", done: ["each row cites file:line"]}. Then call the same delegation again.\',' '\n'
     '  } as EngineTextEntry<string>,' '\n'
     '  card: {' '\n'
     '    ko: {' '\n'
     "      missing: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ '지금 예산을 찾을 수 없어 작업 카드를 저장하지 못했다.'," '\n'
     "      deliverable: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ 'deliverable 은 1~300자여야 한다.'," '\n'
     "      done: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ 'done 은 각 300자 이하 1~5줄이어야 한다.'," '\n'
     "      targets: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ 'targets 의 수는 0 이상 정수여야 하고 note 는 300자 이하여야 한다.'," '\n'
     "      verify: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ 'verify 는 label 1~300자와 status(planned·done·skipped)를 가진 0~5개 항목이어야 한다.'," '\n'
     "      conflicts: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ 'conflicts 는 각 300자 이하 0~5줄이어야 한다.'," '\n'
     "      state: /* i18n-keep: 모델에게만 가는 work_card 도구 오류 */ 'state 는 working·done·waiting-user·blocked 중 하나여야 한다.'," '\n'
     '    },' '\n'
     '    en: {' '\n'
     "      missing: 'The current budget was not found, so the work card was not saved.'," '\n'
     "      deliverable: 'deliverable must be 1–300 characters.'," '\n'
     "      done: 'done must be 1–5 lines of at most 300 characters each.'," '\n'
     "      targets: 'targets counts must be non-negative integers and note at most 300 characters.'," '\n'
     "      verify: 'verify must be 0–5 items with a label of 1–300 characters and a status (planned, done or skipped).'," '\n'
     "      conflicts: 'conflicts must be 0–5 lines of at most 300 characters each.'," '\n'
     "      state: 'state must be one of working, done, waiting-user or blocked.'," '\n'
     '    },' '\n'
     "  } as EngineTextEntry<Record<'missing' | 'deliverable' | 'done' | 'targets' | 'verify' | 'conflicts' | 'state', string>>," '\n'
     '};' '\n'
     '' '\n'
     "const NO_LIMIT_TEXT: EngineTextEntry<string> = { ko: /* i18n-keep: 모델에게만 가는 사용량 글의 상한 자리 */ '제한 없음', en: 'no limit' };"),
    ('src/backend/request-budget.ts',
     "export function limitText(budget: RequestBudget, limit: number, language: InstructionLanguage = 'ko'): string {" '\n'
     '  return budget.unlimited ? engineText(NO_LIMIT_TEXT, language) : String(limit);' '\n'
     '}' '\n'
     '' '\n'
     '/** 쓴 양/상한 글자. 시간은 분 단위. */' '\n'
     'function amountText(counter: BudgetCounter, budget: RequestBudget, language: InstructionLanguage): string {' '\n'
     "  if (counter === 'time') return `${Math.floor(budget.used.activeMs / 60000)}/${limitText(budget, budget.limits.timeMinutes, language)}`;" '\n'
     '  return `${budget.used[counter]}/${limitText(budget, budget.limits[counter], language)}`;' '\n'
     '}' '\n'
     '' '\n'
     '/** 사용자에게 가는 한도 거절(직접 위임·다시 맡기기): wire 키 budget.refusal.<항목> 과 인자 {used, limit}(시간은 분). */' '\n'
     'export function refusalWire(reason: BudgetCounter, budget: RequestBudget): WireText {' '\n'
     "  const used = reason === 'time' ? Math.floor(budget.used.activeMs / 60000) : budget.used[reason];" '\n'
     "  const limit = reason === 'time' ? budget.limits.timeMinutes : budget.limits[reason];" '\n'
     '  return { key: `budget.refusal.${reason}`, args: { used, limit } };' '\n'
     '}' '\n'
     '' '\n'
     '/** 거절 글: 어떤 한도에 닿았고 무엇을 하지 말아야 하는지. */' '\n'
     "export function refusal(reason: BudgetCounter, budget: RequestBudget, language: InstructionLanguage = 'ko'): string {" '\n'
     '  return engineText(BUDGET_TEXT.refusal, language)(engineText(COUNTER_NAME[reason], language), amountText(reason, budget, language));' '\n'
     '}' '\n'
     '' '\n'
     '/** 이어 가기 글: 사용자가 늘린 항목과 늘린 뒤 쓴양/상한, 끊긴 도구 호출이 예산 한도 때문이라는 것. */' '\n'
     "export function continueText(reason: BudgetCounter, budget: RequestBudget, language: InstructionLanguage = 'ko'): string {" '\n'
     '  return engineText(BUDGET_TEXT.continueText, language)(engineText(COUNTER_NAME[reason], language), amountText(reason, budget, language));' '\n'
     '}' '\n'
     '' '\n'
     '/** 카드 요구 거절 글: 첫 위임 전에 작업 카드가 없을 때. */' '\n'
     "export function cardMissing(language: InstructionLanguage = 'ko'): string {" '\n'
     '  return engineText(BUDGET_TEXT.cardMissing, language);' '\n'
     '}'),
    ('src/backend/request-budget.ts',
     'export function budgetUnitOf(setting: BudgetLimits | undefined): BudgetUnit {' '\n'
     '  if (!setting) return { ...DEFAULT_BUDGET, defaultUnlimited: true };' '\n'
     '  return { timeMinutes: setting.timeMinutes, delegations: setting.delegations, commands: setting.commands, reviews: setting.reviews, checks: setting.checks };' '\n'
     '}'),
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """budget.ts: the LINES blocks as of LAIR_COMMIT (git show, or --lair-copy), each asserted once."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    out = []
    for f, w in LINES:
        if f not in texts:
            if args.lair_copy:
                texts[f] = (Path(args.lair_copy) / f).read_text()
            else:
                texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                          text=True, check=True).stdout
        lines = texts[f].split('\n')
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (f, w[:60], hits)
        out.append(w)
    (dst / 'budget.ts').write_text('\n'.join(out) + '\n')
    return dst


SAFE = 2 ** 53 - 1
MS = [0, 1, 59999, 60000, 60001, 119999, 120000, 7199999, 7200000, 7200001, 86400000, SAFE - 59999, SAFE]
COUNTS = [0, 1, 2, 3, 23, 24, 25, 99, 999, -1, SAFE, -SAFE]
LIMITS = [[120, 24, 3, 2, 1], [0, 0, 0, 0, 0], [1, 1, 1, 1, 1], [1440, 999, 99, 99, 99], [60, 12, 2, 2, 1],
          [SAFE, SAFE, SAFE, SAFE, SAFE], [-SAFE, -1, -SAFE, -7, -SAFE], [10, 1, 1, 1, 1]]
LANGS = [0, 1, 2, 3]     # judge: ko, en, ja, zh (no ja / zh entries: ko); the Pruv / hand side gets the same code


def rand_int(r):
    k = r.random()
    if k < 0.5:
        return r.randint(0, 100)
    if k < 0.8:
        return r.randint(0, 10 ** r.randint(1, 15))
    return r.choice([-1, -r.randint(1, SAFE), SAFE, r.randint(0, SAFE)])


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for reason in range(5):
        for lang in LANGS:
            for unl in (0, 1):
                for lim in LIMITS:
                    for k, ms in enumerate(MS):
                        used = [COUNTS[(k + j) % len(COUNTS)] for j in range(4)]
                        cases.append({'p': 'R', 'r': reason, 'ms': ms, 'u': used, 'l': lim, 'unl': unl, 'lang': lang})
    for _ in range(args.random):
        cases.append({'p': 'R', 'r': r.randrange(5), 'ms': r.choice(MS) if r.random() < 0.3 else r.randint(0, r.choice([10 ** 9, SAFE])),
                      'u': [rand_int(r) for _ in range(4)], 'l': [rand_int(r) for _ in range(5)],
                      'unl': r.randrange(2), 'lang': r.choice(LANGS)})
    for lang in LANGS:
        for unl in (0, 1):
            for lim in [0, 1, 9, 10, 120, 1440, -1, -SAFE, SAFE, 10 ** 15]:
                cases.append({'p': 'L', 'unl': unl, 'lim': lim, 'lang': lang})
        cases.append({'p': 'C', 'lang': lang})
    for has in (0, 1):
        for lim in LIMITS:
            cases.append({'p': 'B', 'has': has, 'l': lim})
    for _ in range(200):
        cases.append({'p': 'B', 'has': r.randrange(2), 'l': [rand_int(r) for _ in range(5)]})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'R':
        return ' '.join(str(x) for x in ['R', cs['r'], cs['ms'], *cs['u'], *cs['l'], cs['unl'], cs['lang']])
    if p == 'L':
        return f"L {cs['unl']} {cs['lim']} {cs['lang']}"
    if p == 'C':
        return f"C {cs['lang']}"
    return ' '.join(str(x) for x in ['B', cs['has'], *cs['l']])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Out for sol::pruv_owned::PruvOwned<u8> { fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } fn tlen(&self) -> usize { self.as_slice().len() } }'
WIRE_RUST = 'let w = sol::refusal_wire(reason, used_ms, used, limits); (w.key, w.used, w.limit)'
WIRE_LLVM = ('(sol::refusal_wire_key(reason).text(), sol::refusal_wire_used(reason, used_ms, used), '
             'sol::refusal_wire_limit(reason, limits))')


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. rs/llvm: root.pruv cut at the WIRE line plus wire_llvm.pruv (R-6f-16 is rs/rust
    only: LGRECOUT-L1 / LMAPAH-G1). Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if backend == 'llvm':
        s = root.read_text()
        assert s.count(WIRE_MARK) == 1
        cut = out / 'src'
        cut.mkdir(exist_ok=True)
        (cut / 'root.pruv').write_text(s[:s.index(WIRE_MARK)] + (HERE / 'wire_llvm.pruv').read_text())
        root = cut / 'root.pruv'
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'budgettext', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/budgettext.rs'))
                       .replace('@WIRE@', WIRE_LLVM if backend == 'llvm' else WIRE_RUST)
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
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
    """Returns ((diffs, wire_diffs), err). wire_diffs: the refusalWire column of R cases (rs/llvm: off the gate)."""
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, wire = [], []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] == want:
                continue
            if cs['p'] == 'R' and res[lane].split(' ')[:2] == want.split(' ')[:2]:
                wire.append((lane, cs, want, res[lane]))
            else:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, wire), None


def structure():
    """fn and struct names in order: root.pruv (above the WIRE line and the WireText part) against hand/budgettext.rs."""
    pat = re.compile(r'^(?:pub )?(fn|struct) (\w+)', re.M)
    a = pat.findall(ROOT.read_text())
    b = pat.findall((HERE / 'hand/budgettext.rs').read_text())
    return a, b


def run_cases(cases, expect):
    failed = False
    a, b = structure()
    print(f'structure: root.pruv {len(a)} items, hand {len(b)} items, diff {0 if a == b else "NONZERO"}')
    if a != b:
        print('  pruv', a); print('  hand', b); failed = True
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, wire = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        gate = 'off the gate (per-field entries, LGRECOUT-L1 / LMAPAH-G1)' if backend == 'llvm' else 'on the gate'
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; '
              f'refusalWire column {gate}: {len(wire)} differences')
        for d in (diffs + wire)[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs) or (backend == 'rust' and bool(wire))
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv, rs/rust)
MUTANTS = [
    ('minutes', 'o = string_push_int(move o, used_ms / 60000);', 'o = string_push_int(move o, used_ms / 6000);'),
    ('count_slot', 'o = string_push_int(move o, used[reason - 1]);', 'o = string_push_int(move o, limits[reason]);'),
    ('slash', 'o = string_push_char(move o, 47);', 'o = string_push_char(move o, 58);'),
    ('space', 's = string_push_char(move s, 32);', 's = string_push_char(move s, 95);'),
    ('no_limit_en', 'return "no limit";', 'return "no-limit";'),
    ('unlimited_flip', '  if unlimited {\n    let nl', '  if !unlimited {\n    let nl'),
    ('name_commands', '"빌드·명령"', '"빌드/명령"'),
    ('pre_en', '"The request budget limit ("', '"The request budget limit ["'),
    ('lang_en', '  if lang == 1 {\n    return "The user raised', '  if lang == 0 {\n    return "The user raised'),
    ('continue_pre_swap', 'let pre: str = continue_pre(lang);', 'let pre: str = refusal_pre(lang);'),
    ('card_en', 'with the work_card tool', 'with the work-card tool'),
    ('wire_key', '"budget.refusal."', '"budget.refusals"'),
    ('wire_used', '    u = used[reason - 1];', '    u = used[0];'),
    ('unit_default', 'checks: default_checks(), default_unlimited: true', 'checks: default_reviews(), default_unlimited: true'),
    ('unit_flag', 'checks: limits[4], default_unlimited: false', 'checks: limits[4], default_unlimited: true'),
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
            n = len(res[0]) + len(res[1]) if res else 0
            status = 'detected (runner failed)' if rerr else f'detected ({n} cases)' if n else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} n={n:<7} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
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
