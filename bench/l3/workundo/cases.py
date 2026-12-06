"""Case generator and mutants for the work-undo port."""
import itertools
import random

LIMIT_MS = 100_000_000_000_000
# Mutants rewrite exactly one place of root.pruv; each must be killed by the verifier or the judge.
MUTANTS = {
    'unstable_ties': ('seqs[previous] >= seqs[i]', 'seqs[previous] > seqs[i]'),
    'late_import': ('|| imported_at < started_at {', '|| imported_at <= started_at {'),
    'skip_path': ('if !path_same { return THREAD_CHANGED; }', 'if false { return THREAD_CHANGED; }'),
    'tail_off_by_one': ('if split + 1 >= n || !folder_nonempty', 'if split + 1 > n || !folder_nonempty'),
    'project_boundary': ('if created_at < started_at { return PROJECT_EXISTED; }',
                         'if created_at <= started_at { return PROJECT_EXISTED; }'),
    'memory_rev': ('if rev_is_number && rev_equal { return 0; }', 'if rev_equal { return 0; }'),
    'drop_secret': ('if secret_lost { return MCP_CHANGED; }', 'if false { return MCP_CHANGED; }'),
    'unreadable_rules': ('if rules_state == 2 { return UNKNOWN; }', 'if rules_state == 3 { return UNKNOWN; }'),
}

TEXTS = ['', 'abc', 'abc\n', '\nabc', 'p\nth', 'p\nq\nth', 'p\nth\n', '경로\n스레드🙂', 'a\0b\nc\0d', '\n', 'p\n\nth']
THREADS = ['', 'th', 't', 'thh', 'tx', 'q\nth', '스레드🙂', 'c\0d', 'abc', 'h']
# Names Lair accepts on a thread, enough to build a list without duplicate keys.
ATTACH_LIMIT = 2
ALLOWED_LIMIT = 5  # unused allowed names the judge can give a session (engine, createdAt, updatedAt, seenAt, instructionLanguage)


def thread_base():
    return ['found', 'blocked', 'bad', 'draft', 'attach', 'changed', 'bobj', 'bsame', 'src', 'folder', 'origin',
            'othread', 'imported', 'started', 'path', 'count', 'present', 'sthread', 'last', 'lref', 'lstore']


THREAD_PASS = [1, 0, 0, 0, 0, 0, 1, 1, 'p\nth', 1, 1, 'th', 2000, 1000, 1, 1, 1, 'th', 1, 0, 0]
THREAD_FAIL = {  # index -> value that makes the rung fail
    0: 0, 1: 1, 2: 1, 3: 1, 4: 1, 5: 1, 6: 0, 7: 0, 9: 0, 10: 0, 14: 0, 16: 0, 18: 0, 19: 1, 20: 1,
}
MCP_PASS = [1, 0, 0, 1, 1, 0, 0]
MCP_FAIL = {0: 0, 1: 1, 2: 1, 3: 0, 4: 0, 5: 1, 6: 1}
PROJECT_PASS = [1, 2000, 1000, 0, 0, 0, 0, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
PROJECT_FAIL = {0: 0, 3: 1, 4: 1, 5: 1, 6: 1, 7: 0, 8: 1, 9: 1, 10: 1, 11: 3, 12: 1, 13: 2, 14: 1, 15: 1, 16: 4,
                17: 1, 18: 1, 19: 1, 20: 1, 21: 2, 22: 1}


def ladder(base, fails, rng, count):
    """Every rung alone, every pair of rungs, then random subsets, so each rung is shown to win its place."""
    out = [list(base)]
    keys = sorted(fails)
    for key in keys:
        row = list(base)
        row[key] = fails[key]
        out.append(row)
    for a, b in itertools.combinations(keys, 2):
        row = list(base)
        row[a], row[b] = fails[a], fails[b]
        out.append(row)
    for _ in range(count):
        row = list(base)
        for key in keys:
            if rng.random() < 0.25:
                row[key] = fails[key]
        out.append(row)
    return out


def flag_lists(rng, count, width_max):
    out = [([], [], [])]
    for width in range(1, 5):
        for bits in itertools.product(range(2), repeat=3 * width):
            out.append((list(bits[:width]), list(bits[width:2 * width]), list(bits[2 * width:])))
    for _ in range(count):
        width = rng.randrange(1, width_max + 1)
        out.append(tuple(rng.choices(range(2), k=width) for _ in range(3)))
    return out


def thread_fields_ok(allowed, attach, empty):
    # Lair can only hold distinct keys: a field that is neither allowed nor empty and an attachment is one of two names.
    return sum(1 for a, e, t in zip(allowed, empty, attach) if not a and t) <= ATTACH_LIMIT and sum(allowed) <= ALLOWED_LIMIT


def generate(seed, random_count):
    rng = random.Random(seed)
    cases = []
    # undo_order
    cases.append(('undo_order', [], []))
    for kinds in itertools.product([0, 1, 2, 3, 4, -1], repeat=3):
        for seqs in itertools.product([1, 2], repeat=3):
            cases.append(('undo_order', list(kinds), list(seqs)))
    cases.append(('undo_order', [3, 2, 1, 0, 3, 2, 1, 0], [5, 5, 5, 5, 6, 6, 6, 6]))
    cases.append(('undo_order', [0, 0, 0, 0], [7, 7, 7, 7]))
    cases.append(('undo_order', [2, 2, 2], [-3, 0, 3]))
    cases.append(('undo_order', [1, 1], [10 ** 12, -10 ** 12]))
    for _ in range(random_count):
        n = rng.choice([rng.randrange(0, 12), rng.randrange(0, 80)])
        kinds = [rng.choice([0, 1, 2, 3, 3, 2, 5, -2]) for _ in range(n)]
        seqs = [rng.choice([rng.randrange(0, 6), rng.randrange(-1000, 1000), rng.randrange(0, 10 ** 12)]) for _ in range(n)]
        cases.append(('undo_order', kinds, seqs))
    # item predicates
    for c, u in itertools.product(range(2), repeat=2):
        cases.append(('is_open', c, u))
        for g in range(2):
            cases.append(('is_target', c, u, g))
    for kind in range(4):
        for count in [0, 1, 2, 3, 100]:
            cases.append(('empty_value', kind, count))
    # field walks
    for allowed, empty, attach in flag_lists(rng, random_count, 12):
        if len(allowed) <= 12:
            cases.append(('foreign_field', allowed, empty))
        if thread_fields_ok(allowed, attach, empty):
            cases.append(('thread_fields', allowed, empty, attach))
    # ladders
    for row in ladder(THREAD_PASS, THREAD_FAIL, rng, random_count):
        cases.append(('judge_thread', *row))
    for src, other, slot in itertools.product(TEXTS, THREADS, THREADS):
        row = list(THREAD_PASS)
        row[8], row[11], row[17] = src, other, slot
        cases.append(('judge_thread', *row))
        row[12], row[13] = 1000, 1000
        cases.append(('judge_thread', *row))
        row[12] = 999
        cases.append(('judge_thread', *row))
    for count in range(0, 4):
        for present, last in itertools.product(range(2), repeat=2):
            row = list(THREAD_PASS)
            row[15], row[16], row[18] = count, present, last
            cases.append(('judge_thread', *row))
    for _ in range(random_count):
        row = [rng.randrange(2) for _ in range(21)]
        row[0] = 1 if rng.random() < 0.8 else 0
        row[8], row[11], row[17] = rng.choice(TEXTS), rng.choice(THREADS), rng.choice(THREADS)
        row[12], row[13] = rng.randrange(0, LIMIT_MS), rng.randrange(0, LIMIT_MS)
        if rng.random() < 0.3:
            row[13] = row[12]
        row[15] = rng.choice([0, 1, 1, 1, 2, 3])
        for k in (1, 2, 3, 4, 5, 19, 20):
            if rng.random() < 0.75:
                row[k] = 0
        for k in (6, 7, 9, 10, 14, 16, 18):
            if rng.random() < 0.8:
                row[k] = 1
        cases.append(('judge_thread', *row))
    for bits in itertools.product(range(2), repeat=7):
        cases.append(('judge_mcp', *bits))
    for row in ladder(MCP_PASS, MCP_FAIL, rng, 0):
        cases.append(('judge_mcp', *row))
    for bits in itertools.product(range(2), repeat=3):
        cases.append(('judge_memory', *bits))
    for row in ladder(PROJECT_PASS, PROJECT_FAIL, rng, random_count):
        cases.append(('judge_project', *row))
    for rules, foreign, created, started in itertools.product(range(3), [-1, 0, 3], [999, 1000, 1001], [1000]):
        row = list(PROJECT_PASS)
        row[1], row[2], row[6], row[7] = created, started, rules, foreign
        cases.append(('judge_project', *row))
    for _ in range(random_count):
        row = list(PROJECT_PASS)
        row[0] = 1 if rng.random() < 0.9 else 0
        row[2] = rng.randrange(0, LIMIT_MS)
        row[1] = rng.choice([row[2], row[2] - 1, row[2] + 1, rng.randrange(0, LIMIT_MS)])
        for k in (3, 4, 5, 8, 9, 17, 18, 19, 20, 22):
            row[k] = int(rng.random() < 0.12)
        row[6] = rng.choice([0, 0, 0, 1, 2])
        row[7] = rng.choice([-1, -1, -1, 0, 4])
        for k in (10, 11, 12, 13, 14, 15, 16, 21):
            row[k] = rng.choice([0, 0, 0, 0, 1, 7])
        cases.append(('judge_project', *row))
    return cases


def token(arg):
    if isinstance(arg, str):
        return 'x' + arg.encode().hex()
    if isinstance(arg, list):
        return ','.join(map(str, arg)) if arg else '-'
    return str(arg)


def words(case):
    entry, *args = case
    return ' '.join([entry, *map(token, args)])
