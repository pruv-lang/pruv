"""Case generator and mutants for the toml facts port."""
import itertools
import random

# Mutants rewrite exactly one place of root.pruv; each must be killed by the verifier or the judge.
MUTANTS = {
    'crlf_kept': ('text[le - 1] == 13 { le = le - 1; }', 'text[le - 1] == 13 { }'),
    'multi_ignored': ('if opened != 0 { continue; }', 'if false { continue; }'),
    'dedup_off': ('if dedup && c == 0 { dup = true; }', 'if false { dup = true; }'),
    'window_seven': ('if !dup && at < 8 {', 'if !dup && at < 7 {'),
    'search_flip': ('if c < 0 { hi = mid; } else { lo = mid + 1; }', 'if c > 0 { hi = mid; } else { lo = mid + 1; }'),
    'inline_only_group': ('if nested + inline_count != 0 { return nested + inline_count; }', 'if nested != 0 { return nested; }'),
    'cap_off_by_one': ('if count > 200 { return 200; }', 'if count > 201 { return 200; }'),
    'verdict_unread': ('if reads == reads + off + unknown + unread { return 0; }', 'if reads == reads + off + unknown { return 0; }'),
    'inline_close': ('            if depth <= 0 { inline_on = false; }\n            continue;',
                     '            if depth < 0 { inline_on = false; }\n            continue;'),
    'features_flag': ('if key_false(bare, p, "features.hooks") { flags = flags | 4; }',
                      'if key_false(bare, p, "features.hooks") { flags = flags | 2; }'),
    'dq_escape': ('if text[k] == 92 { k = k + 2; } else { k = k + 1; }', 'k = k + 1;'),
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
NAMES_KD = ['', '\U0001f600', '￿', '\U00010000', 'a']


def text_cases(rng, count):
    cases = []
    for line in HEADS + KEYS:
        cases.append(('toml_facts', line))
        cases.append(('toml_hooks_events', line))
    for head in HEADS:
        for key in KEYS:
            for eol in ('\n', '\r\n'):
                body = head + eol + key + eol
                cases.append(('toml_facts', body))
                cases.append(('toml_hooks_events', body))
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
        cases.append(('toml_facts', text))
        cases.append(('toml_hooks_events', text))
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
        cases.append(('toml_facts', body))
        cases.append(('toml_hooks_events', body))
    # a real-looking config
    real = (
        'model = "gpt-5"\n[features]\nhooks = true\n[skills]\nconfig = []\n[agents]\nenabled = false\n'
        '[[hooks.PreToolUse]]\nmatcher = "Bash"\n[[hooks.PreToolUse.hooks]]\ntype = "command"\ncommand = "x # y"\n'
        '[[hooks.Stop]]\nhooks = [\n  { type = "command", command = "a" },\n  { type = "command", command = "b" },\n]\n'
        '[[hooks.SessionStart]]\n[other]\nx = 1\n'
    )
    cases.append(('toml_facts', real))
    cases.append(('toml_hooks_events', real))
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
        cases.append(('pack_verdict', *bits))
    return cases


def generate(seed, count):
    rng = random.Random(seed)
    return text_cases(rng, count) + pack_cases(rng, count)


def token(arg):
    if isinstance(arg, str):
        return 'x' + arg.encode().hex()
    if isinstance(arg, list):
        return ','.join(token(item) for item in arg) if arg else '-'
    return str(arg)


def words(case):
    entry, *args = case
    return ' '.join([entry, *map(token, args)])
