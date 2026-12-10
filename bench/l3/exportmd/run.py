"""Compare the session Markdown port to pinned Lair and run local smoke cells."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / "root.pruv"
HAND = HERE / "hand" / "exportmd.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "dc75b4738"
STATES = ("running", "waiting-approval", "stopping", "completed", "failed", "interrupted", "unknown")
APPROVALS = ("pending", "accepted", "declined", "expired")
DELEGATIONS = ("running", "completed", "failed", "timeout", "stopped", "interrupted", "unknown")
WHEN = "2026-12-04T02:05:00Z"
MUTANTS = (
    ("empty-join-without-newline", r'if end == 0 { return string_from("\n"); }',
     "if end == 0 { return string_new(); }"),
    ("missing-fence-close", r'out = push_export_text(move out, "\n```");', r'out = push_export_text(move out, "\n");'),
    ("omit-command-ellipsis", "bounds.lo, end, end < bounds.hi);", "bounds.lo, end, false);"),
    ("include-changed-results", "if !mentioned(vec_get::<String>(result_paths, i_result_paths), change_paths) {",
     "if true {"),
    ("wrong-filename-separator", 'out = push_export_text(move out, "-");', 'out = push_export_text(move out, "_");'),
    ("chip-count-bound", "if !bulleted || count >= 3 {", "if !bulleted || count >= 4 {"),
    ("chip-gap-without-bullet-test", "if gap && chip_bullet_end(t, lo, hi) == lo {", "if false {"),
)


def chip_gap_texts():
    head = '<<<LAIR_NEXT>>>'
    bodies = []
    for marker in ('- c%d', '%d. c', '* c%d', '• c%d'):
        for chips in range(1, 6):
            for blanks in range(1, 4):
                bodies.append(('\n' * (blanks + 1)).join(marker % i for i in range(chips)))
    bodies += [
        '- a\n\nb', '- a\n\n- b\n\nc\n- d', '- a\n\n<br>\n- b', '- a\n\n- b\n<br>\n- c', '<br>- a\n\n- b', '<br>\n\n- a\n\n- b',
        'a\n\n- b', '- a\nb\n\n- c', 'a\n- b\n\n- c', '- a\n\n- a\n\n- a\n\n- b', '- a\n- a\n- a\n\n- b', '- a\n\n- a\n\n- b\n\n- c',
        '- a\n- b\n- c\n\n- d', '- a\n- b\n\n- c\n- d', '- a\n\n- `x`', '- a\n\n- ' + 'x' * 61, '- a\n\n-', '- a\n\n1.', '- a\n\n1.x',
        '-', '1.', '1.x', '1) x', '1) x\n\n2) y', '1.x\n\n- y', '-x\n\n-y', '• x\n\n◦ y', '◦ y\n\n• x\n\n· z\n\n▪ w',
        '-\u3000x\n\n-\u3000y', '1.\u3000x\n\n2.\u3000y', '- x\n\n\u3000- y', '- a\r\n\r\n- b\r\n\r\n- c\r\n', '- a\n  \t\n- b',
        '- a\n\n\n\nbody', '- a\n\n- b\n\n', '- "a"\n\n"b"', '"- a"\n\n- b', '',
    ]
    for code in range(32):
        c = chr(code)
        bodies += [c, '- a' + c + 'b\n\n- c', '- a\n\n' + c + '\n- b', '- a\n\n-' + c + 'b', c + '- a\n\n- b']
    return ['body\n' + head + '\n' + b for b in bodies] + ['', head, 'body\n' + head]


def control_fixtures():
    """fixed inputs that the random generator rarely makes (GAPS LMAPWXWY-T1)"""
    chars = [chr(code) for code in range(32)] + ['"', "\\", "\u2028", "\u2029"]
    base = {"title": "t", "projectPath": "p", "createdAt": WHEN, "updatedAt": WHEN, "turns": []}
    plain = {"id": "t0", "status": "completed", "createdAt": WHEN, "prompt": "q", "reply": "r"}
    for c in chars:
        text = "a" + c + "b"
        language = "en" if ord(c) % 2 else "ko"
        task = {"turnId": "t0", "engine": "codex", "model": text, "mode": "research", "status": "completed",
                "task": text}
        for turn in ({**plain, "prompt": text}, {**plain, "reply": text}):
            yield "turn", {**base, "turns": [turn]}, language, 0
        yield "turn", {**base, "turns": [plain], "delegations": [task]}, language, 0
        yield "head", {**base, "title": text}, language
        yield "head", {**base, "projectPath": text}, language
        yield "memories", [text], language
    for language in ("ko", "en"):
        empty = {**plain, "attachments": [], "steers": [], "approvals": [], "changes": [], "resultFiles": []}
        for flag in (False, True):
            current = {
                **plain,
                "attachments": [{"name": "n", "path": "p", "mode": "copy" if flag else "link"}] * 2,
                "approvals": [{"kind": "question", "status": "accepted", "questions": [{"question": "q"}],
                               "answers": {"q": "y"} if flag else {}}] * 2,
                "resultFiles": [{"path": "p", "source": "changed" if flag else "generated"}] * 2,
            }
            compaction = {"afterTurnId": "t0", "createdAt": WHEN, "trigger": "auto" if flag else "manual",
                          "status": "completed"}
            yield "turn", {**base, "turns": [current], "compactions": [compaction] * 2}, language, 0
            yield "head", {**base, "noFolder": flag}, language
            yield "turn", {**base, "turns": [empty], "delegations": [], "compactions": []}, language, 0
        yield "head", base, language
        yield "memories", [], language
        yield "document", base, language, []
        for reply in ("", "<<<LAIR_NEXT>>>"):
            yield "turn", {**base, "turns": [{**plain, "reply": reply}]}, language, 0
    yield "results", [], []
    for reply in ("", "<<<LAIR_NEXT>>>"):
        for status in (0, 3):
            yield "reply", reply, status


def fixtures(seed, trials):
    samples = [
        "", "x", " ", "`", " \t\r\n\v\f", "\n\n 한 글 \t\n 둘째", "\u00a0\nX", "\ufeff한\u2028", "\x00\x7f",
        "😺\n", "x😺x", "x" * 39 + "😺", "x" * 40 + "😺", "x" * 39 + " " + "x",
        ". .x", "...", 'a\\/:*?"<>|\t\x00', "a\nb`c", "``a``", "~~~\n답  \n",
        "  ```rs\r\nx\n~~~", "\v```\n\n\n   \n", "\u00a0```", "a\n\n\n\nb",
        "\n\n\n", "a\n\n \n \u00a0    ", "text\n<<<LAIR_MEM", "x\n<<<LAIR_NEXT>>>\n- next",
        "text\n<<<LAIR_REPORT>>>\n- Verified: ran\n<<<LAIR_MEMORY>>>\n- session: memo",
        "<plan>\nplan\n</plan>\nreply",
    ]
    for text in samples:
        for maximum in (-9, -2, -1, 0, 1, 2, 3, 39, 40, 200):
            yield "first", text, maximum
        for kind in ("block", "code", "join"):
            yield kind, text
        for language in ("ko", "en"):
            yield "name", text, language
        for status in range(len(STATES)):
            yield "reply", text, status
    for results, changes in (([], []), ([], ["a"]), (["a", "a", "b", ""], ["a", "z"]),
                             (["a", "a", "b", ""], []), (["", "a"], ["", "a"])):
        yield "results", results, changes

    def turn(status, raw, index):
        return {"id": f"t{index}", "status": status, "createdAt": WHEN, "prompt": raw, "reply": raw}

    minimal = turn("completed", "", 0)
    one = turn("running", "요청\n~~~", 1)
    async_reply = ("<send_user_message_question_reply>\n"
                   '[{"answer":"yes","question":"Proceed?","questionItemId":'
                   '"[\\\"request_user_input_async\\\",\\\"item\\\",0]"}]\n'
                   "</send_user_message_question_reply>")
    one.update({
        "prompt": async_reply,
        "execution": {"engine": "agy", "model": "M"},
        "handoff": {"from": ["lair", "codex", "unknown", "none"], "chars": 1234},
        "delivery": {"delegationIds": ["one"]},
        "attachments": [{"name": "파일", "path": "a`\nb", "mode": "copy"},
                        {"name": "첨부", "path": "a", "mode": "link"}],
        "steers": [{"createdAt": WHEN, "text": "x" * 1999 + "😺"}, {"text": async_reply}],
        "completedAt": "invalid", "reply": "r\n<<<LAIR_REP", "error": " \n 이유\nsecond",
        "report": {"verified": ["x" * 999 + "😺"], "unverified": [""], "remaining": ["마무리"]},
        "approvals": (
            [{"kind": "question", "questions": [], "status": "pending"}]
            + [{"kind": "question", "questions": [{"question": status}, {"question": ""}, {"question": "filled"}],
                "status": status, "answers": {"": "", "filled": "x" * 499 + "😺"}} for status in APPROVALS]
            + [{"kind": "command", "status": status, "command": ("x" * 298 + "`😺\nignore") if i else ""}
               for i, status in enumerate(APPROVALS)]
            + [{"kind": "change", "status": "accepted", "command": " `a "}]),
        "changes": [{"path": f"path{i}", "kind": kind, "added": i, "removed": i * 1001}
                    for i, kind in enumerate(("added", "deleted", "renamed", "modified", "custom"))],
        "changesDropped": 3,
        "resultFiles": [{"path": "path0"}, {"path": "new", "source": "changed"}, {"path": "new"}],
        "usage": {"inputTokens": 123456, "outputTokens": 0},
    })
    session = {
        "title": "x" * 299 + "😺", "projectPath": "folder`\npath", "engine": "claude",
        "createdAt": WHEN, "updatedAt": WHEN, "turns": [minimal, one], "queue": [{}],
        "delegations": [
            {"turnId": "t1" if i < len(DELEGATIONS) else "other", "engine": engine, "model": "m",
             "mode": "write" if i % 2 else "research", "status": status, "task": "preview",
             **({"fullTask": "x" * 299 + "😺"} if i % 2 else {})}
            for i, (status, engine) in enumerate(zip((*DELEGATIONS, "unknown"),
                ("gemini", "opencode", "grok", "cursor", "qwen", "kiro", "copilot", "codex")))],
        "compactions": [{"afterTurnId": "t0" if i == 0 else "t1", "createdAt": WHEN,
                        "trigger": "auto" if i % 2 else "manual", "status": status}
                        for i, status in enumerate((*STATES, "future"))],
    }
    bare = {"title": "\r\n ", "projectPath": "hidden", "noFolder": True, "turns": []}
    for language in ("ko", "en"):
        for current in (bare, session):
            yield "head", current, language
            for memories in ([], ["\u00a0", "x" * 999 + "😺", " \n  내용  \n other"]):
                yield "memories", memories, language
                yield "document", current, language, memories
        for index in range(len(session["turns"])):
            yield "turn", session, language, index
        for column in (12, 13, 15, 18, 30, 35, 39, 47):
            yield "mismatch", {"title": "", "projectPath": "", "turns": [minimal]}, language, 0, column
        for status in STATES:
            current = {
                **bare, "turns": [{**turn(status, "\u00a0", 0), "error": " \t",
                                  "changesDropped": 10, "handoff": {"from": [], "chars": 0}}],
            }
            yield "turn", current, language, 0

    gaps = chip_gap_texts()
    for text in gaps:
        for status in (STATES.index("completed"), STATES.index("running")):
            yield "reply", text, status
    chip_turn = {**turn("completed", "", 0), "reply": "body\n<<<LAIR_NEXT>>>\n- a\n\n- b\n\nrest"}
    yield "turn", {**bare, "turns": [chip_turn]}, "ko", 0
    yield from control_fixtures()

    rng = random.Random(seed)
    alphabet = ["\n", "\r", "\t", " ", "한", "😺", "x", "`", "~", "/", ".", "\u00a0", "\u2028"]

    def word():
        return "".join(rng.choices(alphabet, k=rng.randrange(30)))

    for trial in range(trials):
        language = rng.choice(("ko", "en"))
        text = word() + rng.choice(samples)
        status = rng.randrange(len(STATES))
        yield "first", text, rng.randrange(-10, 46)
        yield "block", text
        yield "code", text
        yield "join", text + word()
        yield "name", text, language
        yield "reply", text, status
        pool = [word(), word(), ""]
        paths = rng.choices(pool, k=rng.randrange(8))
        changes = rng.choices(pool, k=rng.randrange(6))
        yield "results", paths, changes
        t = turn(STATES[status], word(), trial)
        t["reply"] = text
        t["resultFiles"] = [{"path": path, "source": rng.choice(("changed", "generated"))} for path in paths]
        t["changes"] = [{"path": path, "kind": rng.choice(("added", "modified", "future")),
                         "added": rng.randrange(1234), "removed": rng.randrange(30)} for path in changes]
        if trial % 3 == 0:
            t["attachments"] = [{"name": word(), "path": word(), "mode": "copy"}]
        if trial % 3 == 1:
            t["steers"] = [{"text": word(), "createdAt": WHEN}]
        current = {**bare, "title": word(), "noFolder": trial % 2 == 0, "projectPath": word(), "turns": [t]}
        memories = [word()] if trial % 2 else []
        yield "head", current, language
        yield "turn", current, language, 0
        yield "memories", memories, language
        yield "document", current, language, memories


def run(command, **kwargs):
    env = {**os.environ, "TZ": "UTC"}
    result = subprocess.run([str(part) for part in command], capture_output=True, timeout=600, env=env, **kwargs)
    if result.returncode:
        output = (result.stdout[-4000:] + result.stderr).decode("utf-8", errors="replace")
        raise RuntimeError(f"{command[0]}: exit {result.returncode}\n{output}")
    return result.stdout


def prepare(work, args):
    source = args.lair_copy
    if source is None:
        source = work / "lair"
        paths = re.findall(r'^\s+"(src/[^"]+\.ts)": "[0-9a-f]{64}"', (HERE / "judge.mjs").read_text(), re.M)
        assert paths
        for path in paths:
            dest = source / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(run(["git", "-C", LAIR, "show", f"{COMMIT}:{path}"]))
    tests = list(fixtures(args.seed, args.random))
    test_file, wire, answers = (work / name for name in ("cases.json", "cases.txt", "answers.json"))
    test_file.write_text(json.dumps(tests), encoding="ascii")
    run([os.getenv("NODE", "node"), HERE / "judge.mjs", source, test_file, wire, answers])
    answers = json.loads(answers.read_text())
    known = sum(row["raw"] != row["spec"] for row in answers)
    print(f"Node {COMMIT}: {len(tests)} cases, {known} KD-adjusted answers", flush=True)
    return tests, wire, answers


def compare(exe, fixture, label, lane):
    tests, wire, expected = fixture
    rows = run([exe, lane, wire]).decode("ascii").splitlines()
    if len(rows) != len(tests):
        raise RuntimeError(f"{label}/{lane}: {len(rows)} answers for {len(tests)} cases")
    failures = []
    for i, (row, test, want) in enumerate(zip(rows, tests, expected), 1):
        got = json.loads(row) if test[0] == "results" else bytes.fromhex(row).decode("utf-8")
        if got != want["spec"]:
            failures.append((i, test[0], want["spec"], got))
    print(f"{label}/{lane}: {len(tests)} cases, {len(failures)} unexplained", flush=True)
    for index, name, want, got in failures[:3]:
        if isinstance(want, str):
            point = next((i for i, (a, b) in enumerate(zip(want, got)) if a != b), min(len(want), len(got)))
            print(f"  #{index} {name} offset {point}: {want[point:point + 60]!r} != {got[point:point + 60]!r}")
        else:
            print(f"  #{index} {name}: {want!r} != {got!r}")
    return len(failures)


def structure():
    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    hand, pruv = (pattern.findall(path.read_text()) for path in (HAND, ROOT))
    if hand != pruv:
        raise RuntimeError("hand and Pruv function lists differ")
    print(f"Structure: {len(hand)} functions in the same order", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if args.rounds <= 0 or args.random < 0 or (args.hand_only and args.only != "cases"):
        parser.error("use positive rounds, nonnegative random count, and --only cases with --hand-only")
    structure()
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as directory:
        work = Path(directory)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            source = work / "main.rs"
            source.write_text(harness.replace("@OUTIMPL@", ""))
            exe = work / "runner"
            rustc = shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(bool(compare(exe, fixture, "hand-only", "hand")))

        module = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(module)
        module.loader.exec_module(common)
        g2, command = common.configure(work)

        def build(backend, root, directory):
            glue = ("impl Text for pruv::pruv_owned::PruvText { "
                    "fn bytes(&self) -> &[u8] { self.as_slice() } }") if backend == "llvm" else ""
            return common.build(g2, command, "rs", backend, root, directory,
                                harness.replace("@OUTIMPL@", glue), "exportmd",
                                ["--manifest", str(root.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache")])

        failure = False
        baseline = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                print(f"{label}: verified and built", flush=True)
                if fixture:
                    bad = sum(compare(exe, fixture, label, lane) for lane in ("hand", "pruv"))
                    failure |= bad > 0
                    if backend == "rust":
                        baseline = bad == 0
                if args.only in (None, "perf"):
                    print(run([exe, "perf", args.rounds]).decode("utf-8"), end="", flush=True)
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failure = True

        if args.only in (None, "mutants"):
            if not baseline:
                raise RuntimeError("mutants require a clean rs/rust baseline")
            killed = 0
            original = ROOT.read_text()
            for name, before, after in MUTANTS:
                if original.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / name
                directory.mkdir()
                root = directory / "root.pruv"
                root.write_text(original.replace(before, after, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    exe = build("rust", root, directory)
                except RuntimeError as error:
                    if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                        print(f"{name}: rejected by verifier", flush=True)
                        killed += 1
                        continue
                    raise
                killed += compare(exe, fixture, "mutant " + name, "pruv") > 0
            print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
            failure |= killed != len(MUTANTS)
        return int(failure)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
