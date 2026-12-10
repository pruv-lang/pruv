"""Case generator and mutants for the toml facts port."""
import itertools
import random

# Mutants rewrite exactly one place of root.pruv; each must be killed by the verifier or the judge.
MUTANTS = {
    'crlf_kept': ('text[le - 1] == 13 { le = le - 1; }', 'text[le - 1] == 13 { }'),
    'multi_ignored': ('if opened != Multi::Closed { continue; }', 'if false { continue; }'),
    'dedup_off': ('if dedup && c == 0 { dup = true; }', 'if false { dup = true; }'),
    'window_seven': ('if !dup && at < NAMES_LIMIT {', 'if !dup && at < 7 {'),
    'names_nine': ('if len(win) == NAMES_LIMIT { vec_truncate::<usize>(inout win, 7); }\n', ''),
    'search_flip': ('if c < 0 { hi = mid; } else { lo = mid + 1; }', 'if c > 0 { hi = mid; } else { lo = mid + 1; }'),
    'event_dup': ('        if c == 0 { return; }\n', ''),
    'inline_only_group': ('if nested + inline_count != 0 { return nested + inline_count; }', 'if nested != 0 { return nested; }'),
    'cap_off_by_one': ('if n > COUNT_LIMIT { count = COUNT_LIMIT; }', 'if n > 201 { count = COUNT_LIMIT; }'),
    'more_at_cap': ('more: n > COUNT_LIMIT,', 'more: n >= COUNT_LIMIT,'),
    'hooks_more_at_cap': ('more: count > 200,', 'more: count >= 200,'),
    'verdict_only': ('if reads == len(states) { return Verdict::Used; }', 'if reads > 0 { return Verdict::Used; }'),
    'verdict_empty_used': ('    if reads > 0 {\n        if reads == len(states)', '    if reads > 0 || len(states) == 0 {\n        if reads == len(states)'),
    'verdict_unknown': ('if unknown { return Verdict::Unknown; }', 'if unknown { return Verdict::Unread; }'),
    'inline_close': ('            if depth <= 0 { inline_on = false; }\n            continue;',
                     '            if depth < 0 { inline_on = false; }\n            continue;'),
    'features_flag': ('if key_false(bare, p, "features.hooks") { hooks_off = true; }',
                      'if key_false(bare, p, "features.hooks") { agents_off = true; }'),
    'dq_escape': ('if text[k] == 92 { k = k + 2; } else { k = k + 1; }', 'k = k + 1;'),
    'close_swapped': ('if mode == Multi::Single {', 'if mode == Multi::Double {'),
    'open_swapped': ('            mode = Multi::Single;\n', '            mode = Multi::Double;\n'),
}

HEADS = [
    '[features]', '[skills]', '[agents]', '[agents.worker]', '[ agents.x ]', '[agents.]', '[agentsx]', '[agents.a b]',
    '[other]', '[]', '[ ]', '[a.b] x', '[a[b]]', '[features] # c', '[skills.config]', '[hooks.group]', '[[skills.config]]',
    '[[ skills.config ]]', '[[skills.config]] x', '[[skills.config]', '[[hooks.PreToolUse]]', '[[hooks.PreToolUse.hooks]]',
    '[[ hooks.Stop ]]', '[[hooks.Stop.hooks]]', '[[hooks.Stop.hooks ]]', '[[hooks.A1]]', '[[hooks.]]', '[[hooks.A.hooksX]]',
    '[[hooks.A]', '[[hooks.A.hooks]] # c', '[[hooks.A]] "s"', '  [[hooks.B]]', '\t[[hooks.Zed.hooks]]', '[[hooks.a.hooks]]',
    '[[hooks.PreToolUse]]\r', '[ features ]', '["features"]', "['skills']", '[agents.é]', '[[hooks.é]]', '[features]]',
    '[features', '[[hooks.A.hooks.hooks]]', '[[hooks.Stop]] [[hooks.X]]',
]
KEYS = [
    'hooks = false', 'hooks=false', 'hooks = true', 'hooks = false # c', 'hooks = "false"', 'hooks = [', 'hooks = []',
    'hooks = [{ a = 1 }]', 'hooks = [{ a = 1 }, { b = [1,2] }]', 'hooks = [ # {', ']', '}]', '{ x = 1 },', '{ y = { z = 1 } },',
    'features.hooks = false', 'features.hooks=false ', 'skills.config = []', 'skills.config=1', 'config = []', 'config=',
    'enabled = false', 'enabled=false  ', 'enabled = true', 'agents.enabled = false', 'agents.enabled = true',
    'x = "a # b"', "x = 'a # b'", "x = '''", 'x = """', "'''", '"""', 'y = """ a \\""" b """', '[ not head """',
    'z = "unterminated', "z = 'unterminated", '\\', 'a = "\\\\"', '# comment [[hooks.X]]', '', 'a = "é" # ü',
    'hooks = [{ a = "}" }, { b = \'{\' }]', 'hooks = false', ' [features]', 'hooks = false ', 'hooks = false ',
    'hooks = [ { a = 1 }]', '  hooks  =  false  ', 'hooks = false x', 'hooks = fals', 'hooks = falsefalse', '"""x"""',
    "'''x'''", '"""x" "', 'a = """\\', "a = '''\\", 'k = """ ] """ ]', "k = ''' [[hooks.X]] '''", 'q = "\\" [features]',
    'hooks = [{}, {}, {}]', 'hooks = [[{}], {}]', 'hooks = [{ a = [{}] }]', 'hooks = [] }', 'é = 1', '😀 = "😀" # 😀', 'hooks',
    'hooks =', 'hooks = [ {', '} ]', ' ] ', '"""\\"""', "x = ''", 'x = ""', 'x = "" ""',
]
EVENTS = ['PreToolUse', 'PostToolUse', 'Stop', 'SessionStart', 'A', 'a', 'Zed', 'zed', 'Notification', 'UserPromptSubmit']
NAMES = ['alpha', 'beta', 'Beta', 'a', 'ab', 'b', '', 'é', 'z', 'zz', '스킬', 'x y', 'éa', 'ａ', 'ABC', 'abc', 'a\0b']
STATES = ['reads', 'off', 'unknown', 'unread']
NAMES_KD = ['', '\U0001f600', '￿', '\U00010000', 'a']


def text_cases(rng, count):
    cases = []
    for line in HEADS + KEYS:
        cases.append(('codex_ext_facts', line))
        cases.append(('codex_ext_count', line))
    for head in HEADS:
        for key in KEYS:
            for eol in ('\n', '\r\n'):
                body = head + eol + key + eol
                cases.append(('codex_ext_facts', body))
                cases.append(('codex_ext_count', body))
    for _ in range(count):
        n = rng.randrange(1, 14)
        lines = []
        for _ in range(n):
            pick = rng.random()
            if pick < 0.38:
                lines.append(rng.choice(HEADS))
            elif pick < 0.45:
                lines.append('[[hooks.%s]]' % rng.choice(EVENTS))
            elif pick < 0.52:
                lines.append('[[hooks.%s.hooks]]' % rng.choice(EVENTS))
            else:
                lines.append(rng.choice(KEYS))
        eol = rng.choice(['\n', '\n', '\r\n', '\r', ''])
        text = ''
        for line in lines:
            text += line + rng.choice(['\n', '\n', '\n', '\r\n'])
        if eol == '\r':
            text = text.replace('\n', '\r')
        elif eol == '':
            text = text.rstrip('\r\n')
        cases.append(('codex_ext_facts', text))
        cases.append(('codex_ext_count', text))
    # multi-line strings that close with a table head or an inline array on the closing line, and escaped quotes
    for body in (
        "x = '''\n'''[[hooks.Stop]]\n", 'x = \'\'\'\na\n\'\'\'[[hooks.Stop]]\n[other]\n',
        'x = \"\"\"\n\"\"\"[[hooks.Stop]]\n', 'x = \"\"\"\nq\\\"\"\"\"[[skills.config]]\n',
        '[[hooks.Stop]]\nx = \'\'\'\n\'\'\'hooks = [ {} ]\n',
        '[[hooks.Stop]]\nhooks = [ \"\\\"]\" ]\nx = 1\n', '[[hooks.Stop]]\nhooks = [ \"\\\"\" , {} ]\n',
        '[[hooks.Stop]]\nhooks = [ \"a\\\\\" , {}, {} ]\n', '[[hooks.Stop]]\nhooks = [ \"\\\"[\" ]\n[[hooks.End]]\n',
        '[[hooks.Stop]]\nhooks = [ \"\\\"\" ]\n[[hooks.End]]\n',
        '[[hooks.Stop]]\n[[hooks.Stop.hooks]]\n[[hooks.Stop.hooks]]\n[[hooks.End]]\n',
        '[[hooks.Stop]]\nhooks = [ {}, {} ]\n[[hooks.End]]\n',
    ):
        cases.append(('codex_ext_facts', body))
        cases.append(('codex_ext_count', body))
    # a real-looking config
    real = (
        'model = "gpt-5"\n[features]\nhooks = true\n[skills]\nconfig = []\n[agents]\nenabled = false\n'
        '[[hooks.PreToolUse]]\nmatcher = "Bash"\n[[hooks.PreToolUse.hooks]]\ntype = "command"\ncommand = "x # y"\n'
        '[[hooks.Stop]]\nhooks = [\n  { type = "command", command = "a" },\n  { type = "command", command = "b" },\n]\n'
        '[[hooks.SessionStart]]\n[other]\nx = 1\n'
    )
    cases.append(('codex_ext_facts', real))
    cases.append(('codex_ext_count', real))
    return cases


def pack_cases(rng, count):
    cases = []
    cases.append(('pack_names', []))
    cases.append(('pack_hooks', 0, []))
    for n in (1, 2, 7, 8, 9, 16, 199, 200, 201, 250):
        names = ['n%03d' % ((k * 7919) % 1000) for k in range(n)]
        cases.append(('pack_names', names))
        cases.append(('pack_hooks', n, names))
        cases.append(('pack_hooks', n, names + names))
    for count_ in (-1, 0, 1, 199, 200, 201, 100000):
        cases.append(('pack_hooks', count_, EVENTS))
        cases.append(('pack_hooks', count_, []))
    for _ in range(count):
        pool = rng.choice([NAMES, EVENTS, NAMES + EVENTS])
        n = rng.randrange(0, 30)
        names = [rng.choice(pool) for _ in range(n)]
        cases.append(('pack_names', names))
        cases.append(('pack_hooks', rng.choice([0, 1, 5, 150, 201, -3]), names))
    for _ in range(40):
        names = [rng.choice(NAMES_KD) for _ in range(rng.randrange(1, 12))]
        cases.append(('pack_names', names))
        cases.append(('pack_hooks', 3, names))
    for _ in range(rng.randrange(3)):
        cases.append(('pack_names', ['%05d' % rng.randrange(100000) for _ in range(300)]))
    for bits in itertools.product(range(3), repeat=4):
        states = [name for name, n in zip(STATES, bits) for _ in range(n)]
        rng.shuffle(states)
        cases.append(('verdict_of', states))
    return cases


def fixed_cases():
    """Inputs random generators rarely make (GAPS LMAPWXWY-T1)."""
    cases = []
    marks = [chr(k) for k in range(32)] + ['"', '\\', "'''", '"""', '\u2028', '\u2029', '\ufeff', '\u00a0']
    for m in marks:
        for text in (
            m,
            f'hooks{m}= false\n', f'[features]\n{m}hooks = false{m}\n', f'[features{m}]\nhooks = false\n',
            f'[{m}agents{m}]\nenabled = false\n', f'[agents.a{m}b]\nenabled = false\n',
            f'x = "a{m}b"\n[[skills.config]]\n', f"x = 'a{m}b'\n[[hooks.Stop]]\n", f'# c{m}[[hooks.Stop]]\n',
            f'[[hooks.St{m}op]]\n', f'[[{m}hooks.Stop{m}]]\n', f'[[hooks.Stop]]\nhooks ={m}[{{}}]{m}\n[[hooks.A.hooks]]\n',
        ):
            cases.append(('codex_ext_facts', text))
            cases.append(('codex_ext_count', text))
        cases.append(('pack_names', [m, 'a' + m, m + 'a', '']))
        cases.append(('pack_hooks', 2, [m, 'a' + m, m, '']))
    for text in ('', '\r\n', '\r\n\r\n', '\n', 'x = \'\'\'', 'x = """', '[[hooks.A]]\n[[hooks.A]]\n[[hooks.A.hooks]]\n'):
        cases.append(('codex_ext_facts', text))
        cases.append(('codex_ext_count', text))
    cases.append(('pack_names', []))
    for count in (-1, 0, 1, 200, 201):
        cases.append(('pack_hooks', count, []))
        cases.append(('pack_hooks', count, ['Stop', 'Stop', 'A', 'A']))
    for n in (8, 9, 200, 201):
        names = ['n%03d' % k for k in range(n)]
        for order in (names, names[::-1]):
            cases.append(('pack_names', order))
            cases.append(('pack_hooks', n, order))
    cases.append(('verdict_of', []))
    for state in STATES:
        cases.append(('verdict_of', [state]))
        cases.append(('verdict_of', [state, state]))
        for other in STATES:
            cases.append(('verdict_of', [state, other]))
    return cases


def generate(seed, count):
    rng = random.Random(seed)
    return text_cases(rng, count) + pack_cases(rng, count) + fixed_cases()


def token(arg):
    if isinstance(arg, str):
        return 'x' + arg.encode().hex()
    if isinstance(arg, list):
        return ','.join(token(item) for item in arg) if arg else '-'
    return str(arg)


def words(case):
    entry, *args = case
    return ' '.join([entry, *map(token, args)])
