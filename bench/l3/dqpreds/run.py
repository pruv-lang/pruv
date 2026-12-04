"""LMAP-CY runner: generated cases (boundaries + random) judged by Node on the Lair source at a5814a70, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ..] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'a5814a70'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--cells', default='50:20:10000,2000:500:100000', help='perf cells <turns>:<delegations>:<calls> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/dqpreds.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# contracts.ts 472-473 (ENGINE_IDS, ACP_ENGINE_IDS), engines.ts 7-9 (isAcpEngine), run-record.ts 37-42 (deliveryPending),
# delivery-queue.ts appActionToolsOn + canReadMoreOn, quietStart + fromParent + childQuiet + clearsOnSteer, childResultOf,
# undelivered .. inFlightDelivery. The types they name sit in type positions only and are stripped.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
RUNREC = 'src/backend/run-record.ts'
DQ = 'src/backend/delivery-queue.ts'
PIECES = [
    (CONTRACTS, "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];\nexport const ACP_ENGINE_IDS: readonly AcpEngineId[] = ['opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (ENGINES, 'export function isAcpEngine(id: string): id is AcpEngineId {\n  return (ACP_ENGINE_IDS as readonly string[]).includes(id);\n}'),
    (RUNREC, '/** \uacb0\uacfc\ub97c \uc544\uc9c1 \uc804\ub2ec\ud558\uc9c0 \ubabb\ud588\uac70\ub098, \uacb0\uacfc \ubd88\uba85\uc73c\ub85c \uc54c\ub9b0 \ub4a4 \uc815\uc815 \uacb0\uacfc(correctedAt)\ub97c \uc544\uc9c1 \uc804\ub2ec\ud558\uc9c0 \ubabb\ud588\ub2e4. */\nexport function deliveryPending(item: Delegation): boolean {\n  // \ubcf4\ub0b8 \uae00 \ucde8\uc18c\uac00 \uc5c6\uc564 \uc694\uccad\uc774 \uc2dc\uc791\ud55c \uc704\uc784\uc740 \uacb0\uacfc\ub97c \ubaa8\ub378\uc5d0 \ubcf4\ub0b4\uc9c0 \uc54a\ub294\ub2e4(docs/notes/settings-topics-send-cancel-2026-11-02.md N2).\n  if (item.deliveryCanceled) return false;\n  return !item.deliveredTurnId || (item.correctedAt !== undefined && item.correctionDeliveredTurnId === undefined);\n}'),
    (DQ, "/**\n * \uc774 \uc694\uccad\uc774 \uc571 \ub3d9\uc791 \ub3c4\uad6c(\uc774\uc5b4 \uc77d\uae30 \ub3c4\uad6c read-delegation \ud3ec\ud568)\ub97c \ubc1b\ub294\uac00. \uc11c\ube44\uc2a4\uc758 appToolsFor \uac00 \ub3c4\uad6c \ubaa9\ub85d\uc744 \ub9cc\ub4e4 \ub54c\uc640 \uacb0\uacfc \uae00\uc744 \uc790\ub97c\uc9c0 \uc815\ud560 \ub54c\uac00 \uac19\uc740 \ud310\uc815\uc744 \uc4f4\ub2e4.\n * \uc124\uc815\uc774 \ucf1c\uc838 \uc788\uace0, \uc784\uc2dc \ub300\ud654\xb7\uc124\uc815 \ub3c4\uc6b0\ubbf8\xb7\ucc38\uc5ec\uc790 \uc2e4\ud589\uc774 \uc544\ub2c8\uace0, \uc571 \ub3c4\uad6c\ub97c \ubc1b\ub294 \uc5d4\uc9c4\uc77c \ub54c\ub9cc \ucc38\uc774\ub2e4.\n */\nexport function appActionToolsOn(appActionsOn: boolean, session: Pick<Session, 'temporary' | 'settingsAssistant' | 'runAs'>, engine: string | undefined): boolean {\n  if (!appActionsOn || session.temporary || session.settingsAssistant || session.runAs) return false;\n  return engine === 'claude' || engine === 'codex' || engine === 'grok' || (engine !== undefined && isAcpEngine(engine));\n}\n\n/**\n * \uc774 \uc694\uccad\uc758 \uc5d4\uc9c4\uc774 \uc774\uc5b4 \uc77d\uae30 \ub3c4\uad6c\uc5d0 \uc2e4\uc81c\ub85c \ub2ff\ub294\uac00(\uacb0\uacfc \uae00\uc744 \uc790\ub97c\uc9c0\uc758 \ud310\uc815). appActionToolsOn \uc5d0 \ub354\ud574 Codex \ub294 \uc694\uccad \ubaa8\ub4dc\uc640 \uc774\uc5b4 \uac00\ub294 \ub300\ud654\uc778\uc9c0(threadId)\ub85c \uc571 \ub3c4\uad6c\ub97c \ub0b4\uc8fc\ub294 \uae38\uc774 \uc788\ub294\uc9c0\ub3c4 \ubcf8\ub2e4(codexAppToolsReach, \uc5f0\uacb0\ubd80\uc640 \uac19\uc740 \uc870\uac74).\n * Claude\xb7Grok\xb7ACP \uc5f0\uacb0\ubd80\ub294 \ubaa8\ub4dc\xb7\uc7ac\uac1c\uc640 \uc0c1\uad00\uc5c6\uc774 \uc571 \ub3c4\uad6c\ub97c \uadf8\ub300\ub85c \ub0b4\uc900\ub2e4(claude-cli.ts tools, grok-acp.ts appTools).\n */\nexport function canReadMoreOn(appActionsOn: boolean, session: Pick<Session, 'temporary' | 'settingsAssistant' | 'runAs'>, engine: string | undefined,\n  run: { mode: string | undefined; threadId: string | undefined; appTools?: readonly { name: string }[] }): boolean {\n  if (!appActionToolsOn(appActionsOn, session, engine)) return false;\n  return engine !== 'codex' || codexAppToolsReach({ readOnly: codexReadOnly(run.mode), resumed: Boolean(run.threadId), appTools: run.appTools });\n}"),
    (DQ, "/**\n * \uc774 \ud134 \uc2dc\uc791\uc774 '\ubd80\ubaa8 \uc804\ub2ec \uc548 \ud568'\uc778\uac00. \uc608\uc57d\uc774 \uc9c1\uc811 \uc900 \ud45c\uc2dd(spec.noParentReport)\uc774\uac70\ub098, \ub300\uae30 \ud56d\ubaa9\uc774 \ubaa8\ub450 \uc870\uc6a9\ud55c \ud56d\ubaa9\uc77c \ub54c\ub9cc \ucc38\uc774\ub2e4.\n * \uc704\uc784 \uacb0\uacfc \ud56d\ubaa9\uc740 \uc5b4\ub290 \uacbd\ub85c(\ub098\ub214\xb7\ucd94\uac00 \uc9c0\uc2dc \uac70\uc808 \ubcf5\uc6d0\xb7\ubbf8\uc804\uc1a1 \ubcf5\uc6d0)\ub85c \ub2e4\uc2dc \ub9cc\ub4e4\uc5b4\uc838\ub3c4 \ub9e1\uae34 \ud134\uc73c\ub85c \ud310\uc815\ud55c\ub2e4(docs/notes/schedule-child-chat-2026-10-25.md M1).\n * \uc870\uc6a9\ud55c \ud56d\ubaa9\uc740 \ud56d\ubaa9 \ud45c\uc2dd\uc774 \uc788\uac70\ub098, \ubaa8\ub4e0 \ubc88\ud638\uac00 \uc704\uc784\uc774\uace0 \uadf8 \uc704\uc784\uc744 \ub9e1\uae34 \ud134\uc774 noParentReport \uc778 \ud56d\ubaa9\uc774\ub2e4(\ud558\uc704 \uacb0\uacfc \ubc88\ud638\uac00 \uc11e\uc774\uba74 \uc870\uc6a9\ud558\uc9c0 \uc54a\ub2e4).\n */\nexport function quietStart(session: Pick<Session, 'turns' | 'delegations'>, spec: { noParentReport?: true; fromQueue?: QueuedRequest[] }): boolean {\n  if (!spec.fromQueue?.length) return spec.noParentReport === true;\n  return spec.fromQueue.every(item => item.noParentReport === true || (Boolean(item.delivery?.length) && item.delivery!.every(id => {\n    const delegation = session.delegations?.find(entry => entry.id === id);\n    return Boolean(delegation && session.turns.some(turn => turn.id === delegation.turnId && turn.noParentReport));\n  })));\n}\n\n/**\n * \ud558\uc704 \ub300\ud654(parent \uc788\uc74c)\uc5d0\uc11c \uc774 \ubcf4\ub0b8 \uacf3\uc774 \ubd80\ubaa8\uac00 \ubcf4\ub0b8 \uc694\uccad\uc778\uac00(B-843). \ubd80\ubaa8 AI \uac00 \uc9c1\uc811 \ubcf4\ub0c8\uac70\ub098(\ubd80\ubaa8 \ub300\ud654 \ucd9c\ucc98),\n * \uc774 \ud558\uc704\uc5d0 \ubd80\ubaa8\uac00 \ubcf4\ub0b8 \uac19\uc740 \uc0ac\uc2ac(chainId)\uc758 \uc694\uccad\uc774 \uc774\ubbf8 \uc788\uc5b4 \ubd80\ubaa8\uac00 \ub9e1\uae34 \uc77c\uc5d0\uc11c \ub3cc\uc544\uc628 \uacb0\uacfc(\uc190\uc790 \uacb0\uacfc)\uc778 \uacbd\uc6b0\ub2e4.\n */\nexport function fromParent(session: Pick<Session, 'parent' | 'turns'>, from: SentFrom | undefined): boolean {\n  const parent = session.parent;\n  if (!parent || from?.via !== 'ai') return false;\n  return from.sessionId === parent.sessionId\n    || session.turns.some(turn => turn.sentFrom?.via === 'ai' && turn.sentFrom.sessionId === parent.sessionId && turn.sentFrom.chainId === from.chainId);\n}\n\n/**\n * \ud558\uc704 \ub300\ud654\uc758 \uc2dc\uc791\uc774 \ubd80\ubaa8\uc5d0 \uacb0\uacfc\ub97c \ubcf4\ub0b4\uc9c0 \uc54a\ub294 \uc694\uccad\uc778\uac00. \ud558\uc704 \ub300\ud654\uc774\uace0 \ubd80\ubaa8\uac00 \ubcf4\ub0b8 \uc694\uccad\uc774 \uc544\ub2d0 \ub54c\ub9cc \ucc38\uc774\ub2e4(\ubd80\ubaa8 \uc5c6\ub294 \ub300\ud654\ub294 \ub298 \uac70\uc9d3).\n * \ubd80\ubaa8\uac00 \ubcf4\ub0b8 \uc694\uccad: \ubcf4\ub0b8 \uacf3\uc774 \ubd80\ubaa8 \ucd9c\ucc98(fromParent), \ubd80\ubaa8 \uc804\ub2ec\uc744 \ucf20 \uc608\uc57d \ud68c\ucc28(parentReport), \uc704\uc784 \uacb0\uacfc\ub9cc \ubc1b\ub294 \uc2dc\uc791\uc774\uace0\n * \uadf8 \uc704\uc784\uc744 \ub9e1\uae34 \ud134\uc774 \ubaa8\ub450 \uc804\ub2ec \ub300\uc0c1\uc778 \uacbd\uc6b0(\ud558\uc704 \uacb0\uacfc \ubc88\ud638\uac00 \uc11e\uc774\uba74 \uc544\ub2c8\ub2e4).\n * \uc774\uc5b4 \uc2e4\ud589\xb7\ubcf5\uad6c\xb7\uc0c8\ub85c \uc2dc\uc791\uc740 \uc55e \uc694\uccad\uc758 \ud45c\uc2dd\uc744 \uc62e\uae30\uae30\ub9cc \ud558\ubbc0\ub85c \uc5ec\uae30\uc11c \uc0c8\ub85c \ub2ec\uc9c0 \uc54a\ub294\ub2e4.\n */\nexport function childQuiet(session: Pick<Session, 'parent' | 'turns' | 'delegations'>,\n  spec: { parentReport?: true; recovery?: unknown; autoContinue?: unknown; fromQueue?: QueuedRequest[] }, origin: SentFrom | undefined): boolean {\n  if (!session.parent || spec.parentReport || spec.recovery || spec.autoContinue || spec.fromQueue?.some(item => item.continuation)) return false;\n  if (fromParent(session, origin)) return false;\n  const queued = spec.fromQueue ?? [];\n  return !(queued.length > 0 && queued.every(item => Boolean(item.delivery?.length) && item.delivery!.every(id => {\n    const delegation = session.delegations?.find(entry => entry.id === id);\n    return Boolean(delegation && session.turns.some(turn => turn.id === delegation.turnId && !turn.noParentReport));\n  })));\n}\n\n/** \ub07c\uc6cc \ub123\uc740 \uc0ac\ub78c \uae00\uc774 \ubd80\ubaa8 \uc804\ub2ec \uc548 \ud568 \ud45c\uc2dd\uc744 \uc9c0\uc6cc\ub3c4 \ub418\ub294\uac00. \ubd80\ubaa8 \uc5c6\ub294 \ub300\ud654\ub294 \ub298 \ucc38\uc774\uace0, \ud558\uc704 \ub300\ud654\ub294 \uae00\uc758 \ucd9c\ucc98\uac00 \ubd80\ubaa8 \ucd9c\ucc98\uc77c \ub54c\ub9cc \ucc38\uc774\ub2e4. */\nexport function clearsOnSteer(session: Pick<Session, 'parent' | 'turns'>, from: SentFrom | undefined): boolean {\n  return !session.parent || fromParent(session, from);\n}\n"),
    (DQ, 'export function childResultOf(session: Session, id: string): ChildResult | undefined {\n  return session.childResults?.find(entry => entry.id === id);\n}\n'),
    (DQ, "export function undelivered(session: Session, id: string): boolean {\n  const child = childResultOf(session, id);\n  if (child) return !child.deliveredTurnId && !child.droppedAt && !inFlightDelivery(session, id);\n  const item = session.delegations?.find(entry => entry.id === id);\n  // \uc804\uc1a1 \uc911 \ud655\uc778(\uc694\uccad \ud6d1\uae30)\uc740 \uc55e \uc870\uac74\uc774 \ucc38\uc77c \ub54c\ub9cc \ud55c\ub2e4.\n  return Boolean(item && delegationUndelivered(item, false) && !inFlightDelivery(session, id));\n}\n\n/** \uc704\uc784 \uacb0\uacfc\uac00 \uc544\uc9c1 \uc804\ub2ec \ub300\uc0c1\uc778\uac00. \uc804\uc1a1 \uc911(inFlight)\uc778\uc9c0\ub294 \ubd80\ub978 \ucabd\uc774 \uc900\ub2e4(\uc0c8\ub85c \uc2dc\uc791 \ud310\uc815\uc740 \ubbf8\ub9ac \ubaa8\uc740 \uc9d1\ud569\uc73c\ub85c \uc900\ub2e4, B-241). \uc571 \uc885\ub8cc\ub85c \uc911\ub2e8\ub41c \uc704\uc784\uc740 \ub2e4\uc2dc \ucf20 \ub4a4 \ud55c \ubc88 \uc54c\ub9ac\ub824\uace0 \ud45c\uc9c0(restartNotice)\ub97c \ubd99\uc778 \uac83\ub9cc \uc804\ub2ec\ud55c\ub2e4(F9 f-2). */\nexport function delegationUndelivered(item: Delegation, inFlight: boolean): boolean {\n  return item.status !== 'running' && (item.status !== 'interrupted' || item.restartNotice === true) && deliveryPending(item) && !inFlight;\n}\n\n/** \ud655\uc778 \uc804 \ucd94\uac00 \uc9c0\uc2dc\ub97c \ub4e4\uace0 \uc788\uc744 \uc218 \uc788\ub294 \ub3c4\ub294 \uc694\uccad\uc778\uac00(\uc2e4\ud589 \uc911\xb7\uc2b9\uc778 \ub300\uae30\xb7\uba48\ucd94\ub294 \uc911). */\nexport function steerLive(turn: Turn): boolean {\n  return turn.status === 'running' || turn.status === 'waiting-approval' || turn.status === 'stopping';\n}\n\n/** \uc544\uc9c1 \ub3c4\ub294 \uc694\uccad\uc758 \ucd94\uac00 \uc9c0\uc2dc\uac00 \ud655\uc778 \uc804(\ubcf4\ub0b4\ub294 \uc911\xb7\uc5d4\uc9c4\uc774 \ubc1b\uc74c\xb7\ubd88\uba85)\uc73c\ub85c \ub4e4\uace0 \uc788\ub294 \uc704\uc784\uc778\uc9c0. \ubbf8\uc804\ub2ec\ub85c \ubcf4\uc9c0 \uc54a\ub294\ub2e4(docs/notes/delegation-steer-2026-10-02.md 3\ubc88). */\nexport function inFlightDelivery(session: Session, id: string): boolean {\n  return session.turns.some(turn => steerLive(turn) && turn.steers?.some(steer => steer.delivery?.includes(id) && steer.status !== 'delivered'));\n}"),
]

# Not Lair lines: the not-ported host callees of canReadMoreOn. The port takes their answer as `codex_reach`; the judge
# sets it per case (setReach) and these return it.
STUBS = '''let reach = false;
export function setReach(v) { reach = v; }
function codexReadOnly(mode) { return mode === 'plan'; }
function codexAppToolsReach(input) { return reach; }'''


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the STUBS head and the judged lines as of LAIR_COMMIT (no spec.ts: the port has no known difference)"""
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
    (dst / 'lair.ts').write_text(STUBS + '\n\n' + '\n\n'.join(w for _, w in PIECES) + '\n')
    return dst


# ---------------------------------------------------------------- cases
ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
TURN = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown']
DEL = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']
STEER = ['sending', 'accepted', 'delivered', 'unknown']
VIA = ['local', 'remote', 'ai']


def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


# raw values: {'k': 'u'} undefined, {'k': 's', 'v': hex} a string, {'k': 'j', 'v': json} anything else
U = {'k': 'u'}


def S(t):
    return {'k': 's', 'v': hd(t)}


def J(v):
    return {'k': 'j', 'v': v}


def truthy(x):
    if x['k'] == 'u':
        return False
    if x['k'] == 's':
        return x['v'] != '-'
    v = x['v']
    return not (v is None or v is False or v == 0 or v == '')


def defined(x):
    return x['k'] != 'u'


FLAG_VALUES = [U, J(False), J(True), S(''), S('x'), J(0), J(1), J(None)]
ENGINE_VALUES = [S(e) for e in ENGINE_IDS] + [U, S(''), S('Claude'), S('codex '), S('acp'), S('none'), S('opencod'),
                                              S('kiro\x00'), S('제미나이')]


def engine_code(x):
    if x['k'] != 's':
        return -1
    t = bytes.fromhex(x['v']).decode() if x['v'] != '-' else ''
    return ENGINE_IDS.index(t) if t in ENGINE_IDS else -1


def a_case(on, tmp, sa, ra, engine, reach):
    return {'p': 'A', 'on': on, 'temporary': tmp, 'settingsAssistant': sa, 'runAs': ra, 'engine': engine, 'reach': reach}


def a_pins():
    out = []
    for e in ENGINE_VALUES:
        for on in (False, True):
            for reach in (False, True):
                out.append(a_case(on, U, U, U, e, reach))
    for k in range(3):
        for v in FLAG_VALUES:
            for e in (S('claude'), S('codex'), S('cursor'), U):
                f = [U, U, U]
                f[k] = v
                out.append(a_case(True, *f, e, True))
    return out


def r_a(r):
    return a_case(r.random() < 0.8, *[r.choice([U, U, U] + FLAG_VALUES) for _ in range(3)], r.choice(ENGINE_VALUES),
                  r.random() < 0.5)


STAMP = [U, S(''), S('turn-1')]


def p_case(status, rn, can, dl, cor, cdel, fl, ts):
    return {'p': 'P', 'status': status, 'restartNotice': rn, 'canceled': can, 'delivered': dl, 'corrected': cor,
            'correctionDelivered': cdel, 'inFlight': fl, 'turnStatus': ts}


def p_pins():
    out, k = [], 0
    for st in DEL:
        for dl in STAMP:
            for cor in [U, S(''), S('2026-12-05T01:00:00Z')]:
                for cdel in STAMP:
                    for rn in (False, True):
                        for can in (False, True):
                            for fl in (False, True):
                                out.append(p_case(st, rn, can, dl, cor, cdel, fl, TURN[k % len(TURN)]))
                                k += 1
    return out


def r_p(r):
    return p_case(r.choice(DEL), r.random() < 0.3, r.random() < 0.2, r.choice(STAMP), r.choice(STAMP), r.choice(STAMP),
                  r.random() < 0.2, r.choice(TURN))


# worlds: small id pools so finds collide (duplicates, delegation / child overlap, '' ids)
TIDS = ['t1', 't2', 't3', 't4', '', 'T1']
DIDS = ['d1', 'd2', 'd3', 'd4', 'd5', 't1', '']
CIDS = ['c1', 'c2', 'd1']
SESS = ['p', 'q', '', 'P']
CHAINS = ['k1', 'k2', '']


def r_from(r, none=0.2, parent=None):
    x = r.random()
    if x < none:
        return None
    if x < none + 0.2:
        return {'via': r.choice(['local', 'remote'])}
    s = parent if parent is not None and r.random() < 0.3 else r.choice(SESS)
    return {'via': 'ai', 'session': hd(s), 'chain': hd(r.choice(CHAINS))}


def r_world(r):
    parent = None if r.random() < 0.3 else r.choice(SESS)
    turns = []
    for _ in range(r.choice([0, 1, 2, 3, 4, 5])):
        steers = None
        if r.random() < 0.5:
            steers = [{'status': r.choice(STEER),
                       'delivery': None if r.random() < 0.2 else [hd(r.choice(DIDS + CIDS)) for _ in range(r.randrange(4))]}
                      for _ in range(r.randrange(3))]
        turns.append({'id': hd(r.choice(TIDS)), 'status': r.choice(TURN), 'noParent': r.random() < 0.35,
                      'from': r_from(r, 0.3, parent), 'steers': steers})
    dels = None if r.random() < 0.15 else [
        {'id': hd(r.choice(DIDS)), 'turn': hd(r.choice(TIDS)), 'status': r.choice(DEL),
         'delivered': r.choice([U, U, S(''), S('t9')]), 'corrected': r.choice([U, U, U, S(''), S('2026')]),
         'correctionDelivered': r.choice([U, U, S(''), S('t9')]), 'restartNotice': r.random() < 0.25,
         'canceled': r.random() < 0.15} for _ in range(r.randrange(6))]
    children = None if r.random() < 0.4 else [
        {'id': hd(r.choice(CIDS)), 'delivered': r.choice([U, U, S(''), S('t9')]), 'dropped': r.choice([U, U, S(''), S('x')])}
        for _ in range(r.randrange(4))]
    queue = None if r.random() < 0.3 else [
        {'noParent': r.random() < 0.25, 'continuation': r.choice([U, U, U, S(''), S('go')]),
         'delivery': None if r.random() < 0.15 else [hd(r.choice(DIDS + CIDS + ['zz'])) for _ in range(r.randrange(4))]}
        for _ in range(r.randrange(4))]
    spec = {'noParent': r.random() < 0.3, 'parentReport': r.random() < 0.12,
            'recovery': r.choice([U] * 6 + FLAG_VALUES), 'autoContinue': r.choice([U] * 6 + FLAG_VALUES)}
    ids = [hd(r.choice(DIDS + CIDS + ['zz'])) for _ in range(3)]
    return {'p': 'W', 'turns': turns, 'parent': None if parent is None else hd(parent), 'dels': dels, 'children': children,
            'spec': spec, 'queue': queue, 'from': r_from(r, 0.2, parent), 'ids': ids}


def w_pins():
    """hand-made worlds at the edges: no parent / parent '' / from the parent itself / grandchild chain / quiet queues"""
    def turn(id, status='completed', np=False, frm=None, steers=None):
        return {'id': hd(id), 'status': status, 'noParent': np, 'from': frm, 'steers': steers}

    def dl(id, t, status='completed', **kw):
        d = {'id': hd(id), 'turn': hd(t), 'status': status, 'delivered': U, 'corrected': U, 'correctionDelivered': U,
             'restartNotice': False, 'canceled': False}
        d.update(kw)
        return d

    def ai(s, ch):
        return {'via': 'ai', 'session': hd(s), 'chain': hd(ch)}
    spec0 = {'noParent': False, 'parentReport': False, 'recovery': U, 'autoContinue': U}
    q = lambda ids, np=False, cont=U: {'noParent': np, 'continuation': cont, 'delivery': None if ids is None else [hd(i) for i in ids]}
    out = []
    turns = [turn('t1', np=True), turn('t2'), turn('t3', 'running', frm=ai('p', 'k1'),
                                                    steers=[{'status': 'sending', 'delivery': [hd('d3')]},
                                                            {'status': 'delivered', 'delivery': [hd('d1')]}])]
    dels = [dl('d1', 't1'), dl('d2', 't2'), dl('d3', 't2'), dl('d4', 't1', 'interrupted'),
            dl('d5', 't1', 'interrupted', restartNotice=True), dl('d6', 't9', 'running')]
    ids = [hd(x) for x in ['d1', 'd2', 'd3', 'd4', 'd5', 'd6', 'zz', '']]
    for parent in (None, '', 'p', 'q'):
        for frm in (None, {'via': 'local'}, {'via': 'remote'}, ai('p', 'k1'), ai('q', 'k1'), ai('q', 'k2'), ai('', '')):
            for queue in (None, [], [q(['d1'])], [q(['d2'])], [q(['d1', 'd2'])], [q([])], [q(None)], [q(['d1'], np=True)],
                          [q(['d2'], np=True), q(['d1'])], [q(['zz'])], [q(['d1'], cont=S(''))], [q(['d1'], cont=S('go'))]):
                for spec in (spec0, {**spec0, 'noParent': True}, {**spec0, 'parentReport': True},
                             {**spec0, 'recovery': J(0)}, {**spec0, 'autoContinue': S('x')}):
                    out.append({'p': 'W', 'turns': turns, 'parent': None if parent is None else hd(parent), 'dels': dels,
                                'children': [{'id': hd('c1'), 'delivered': U, 'dropped': U},
                                             {'id': hd('d2'), 'delivered': S(''), 'dropped': S('x')}],
                                'spec': spec, 'queue': queue, 'from': frm, 'ids': ids})
    # absent turns' steers, absent delegations / children, '' ids
    out.append({'p': 'W', 'turns': [turn('', 'stopping', steers=[{'status': 'unknown', 'delivery': [hd('')]}])],
                'parent': hd(''), 'dels': None, 'children': None, 'spec': spec0, 'queue': [q([''])], 'from': ai('', ''),
                'ids': [hd(''), hd('d1')]})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}] + a_pins() + p_pins() + w_pins()
    for _ in range(args.random):
        k = r.random()
        cases.append(r_a(r) if k < 0.15 else r_p(r) if k < 0.3 else r_world(r))
    return cases


def lst(xs):
    return ','.join(str(x) for x in xs) if xs else '~'


def opt(x):
    return '~' if x is None else x


def world_line(w):
    turns = w['turns']
    via = [-1 if t['from'] is None else VIA.index(t['from']['via']) for t in turns]
    t_sess = [t['from']['session'] if t['from'] is not None and t['from']['via'] == 'ai' else '-' for t in turns]
    t_chain = [t['from']['chain'] if t['from'] is not None and t['from']['via'] == 'ai' else '-' for t in turns]
    s_turn, s_status, s_off, s_ids = [], [], [0], []
    for i, t in enumerate(turns):
        for st in t['steers'] or []:
            s_turn.append(i)
            s_status.append(STEER.index(st['status']))
            s_ids += st['delivery'] or []
            s_off.append(len(s_ids))
    dels = w['dels'] or []
    ch = w['children'] or []
    queue = w['queue'] or []
    q_off, q_ids = [0], []
    for it in queue:
        q_ids += it['delivery'] or []
        q_off.append(len(q_ids))
    f = w['from']
    fv = -1 if f is None else VIA.index(f['via'])
    sp = w['spec']
    cols = [
        lst([t['id'] for t in turns]), lst([TURN.index(t['status']) for t in turns]), lst([int(t['noParent']) for t in turns]),
        lst(via), lst(t_sess), lst(t_chain), lst(s_turn), lst(s_status), lst(s_off), lst(s_ids),
        lst([d['id'] for d in dels]), lst([d['turn'] for d in dels]), lst([DEL.index(d['status']) for d in dels]),
        lst([int(d['restartNotice']) for d in dels]), lst([int(d['canceled']) for d in dels]),
        lst([int(truthy(d['delivered'])) for d in dels]), lst([int(defined(d['corrected'])) for d in dels]),
        lst([int(defined(d['correctionDelivered'])) for d in dels]),
        lst([x['id'] for x in ch]), lst([int(truthy(x['delivered'])) for x in ch]), lst([int(truthy(x['dropped'])) for x in ch]),
        opt(w['parent']), lst([int(it['noParent']) for it in queue]), lst([int(truthy(it['continuation'])) for it in queue]),
        lst(q_off), lst(q_ids), str(int(sp['noParent'])), str(int(sp['parentReport'])), str(int(truthy(sp['recovery']))),
        str(int(truthy(sp['autoContinue']))), str(fv), opt(f['session'] if fv == 2 else None),
        opt(f['chain'] if fv == 2 else None), lst(w['ids']),
    ]
    return 'W ' + ' '.join(cols)


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'A':
        return (f"A {int(cs['on'])} {int(truthy(cs['temporary']))} {int(truthy(cs['settingsAssistant']))} "
                f"{int(truthy(cs['runAs']))} {engine_code(cs['engine'])} {int(cs['reach'])}")
    if p == 'P':
        return (f"P {DEL.index(cs['status'])} {int(cs['restartNotice'])} {int(cs['canceled'])} {int(truthy(cs['delivered']))} "
                f"{int(defined(cs['corrected']))} {int(defined(cs['correctionDelivered']))} {int(cs['inFlight'])} "
                f"{TURN.index(cs['turnStatus'])}")
    if p == 'W':
        return world_line(cs)
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = ''   # every entry returns a scalar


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
        extra, err = g.build_llvm_objects(sol['ll'], 'dqpreds', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL))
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
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('acp_table', 'let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];\n  let mut k', 'let codes: [i64; 6] = [3, 5, 6, 7, 8, 9];\n  let mut k'),
    ('tools_grok', 'engine == CLAUDE || engine == CODEX || engine == GROK || is_acp_engine(engine);',
     'engine == CLAUDE || engine == CODEX || is_acp_engine(engine);'),
    ('read_codex', 'return engine != CODEX || codex_reach;', 'return codex_reach;'),
    ('pending_corrected', 'return !delivered || (corrected && !correction_delivered);', 'return !delivered || corrected;'),
    ('undeliv_interrupted', 'return status != D_RUNNING && (status != D_INTERRUPTED || restart_notice)',
     'return status != D_RUNNING && (status != D_INTERRUPTED && restart_notice)'),
    ('steer_stopping', 'return status == T_RUNNING || status == T_WAITING || status == T_STOPPING;',
     'return status == T_RUNNING || status == T_WAITING;'),
    ('inflight_delivered', 'if s_status[s] != S_DELIVERED && steer_live', 'if steer_live'),
    ('quiet_empty_item', '  if a >= b {\n    return false;\n  }', '  if a > b {\n    return false;\n  }'),
    ('quiet_flag', 'delivery_all(q_ids, q_off[i], q_off[i + 1], d_id, d_turn, t_id, t_no_parent, true)',
     'delivery_all(q_ids, q_off[i], q_off[i + 1], d_id, d_turn, t_id, t_no_parent, false)'),
    ('from_chain', '&& string_eq(vec_get::<String>(t_from_chain, i), chain) {', '{'),
    ('from_session', 'if string_eq(s, p) {\n            return true;', 'if string_eq(s, s) {\n            return true;'),
    ('child_continuation', 'if q_continuation[i] {\n      return false;', 'if q_continuation[i] && spec_recovery {\n      return false;'),
    ('child_empty_queue', '  if len(q_continuation) == 0 {\n    return true;\n  }', '  if len(q_continuation) == 0 {\n    return false;\n  }'),
    ('undeliv_child_dropped', 'return !c_delivered[c] && !c_dropped[c] &&', 'return !c_delivered[c] &&'),
    ('find_last', '    if string_eq(vec_get::<String>(ids, k), id) {\n      return k;\n    }\n    k = k + 1;',
     '    if string_eq(vec_get::<String>(ids, k), id) && k > 0 {\n      return k;\n    }\n    k = k + 1;'),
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
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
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
        for cell in args.cells.split(','):
            nt, nd, calls = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), nt, nd, calls], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf smoke, loaded (hand and Pruv alternating, median ns per call over {args.rounds} rounds; '
              f'ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<12} turns={n:<5} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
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
