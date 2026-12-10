"""Run the LMAP-HO differential cases, mutants and performance cells."""
import argparse
import importlib.util
from itertools import product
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
HAND = HERE / "hand/termhook.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "9f9b2ef1"
SOURCES = (
    "src/backend/engine-terminal.ts",
    "src/backend/inputs/session-files.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/shared/schedule-lists.ts",
    "src/shared/contracts.ts",
    "src/shared/workspace-files-types.ts",
)
EVENTS = ("SessionStart", "UserPromptSubmit", "PostToolUse", "PermissionRequest",
          "Notification", "Stop", "StopFailure", "AgentTurnComplete", "SessionEnd")
STATES = (None, "working", "waiting", "asking", "ended")
FLAGS = (False, True)
MUTANTS = (
    ("keep-hyphen", "return ascii_space(b) || b == 45 || b == 95;", "return ascii_space(b) || b == 95;"),
    ("keep-uppercase", "move out, b + 32", "move out, b"),
    ("reject-session-limit", "len(s) > 200 { return false;", "len(s) >= 200 { return false;"),
    ("fallback-on-invalid", "if session_id_ok(session_id) { return 1; }", "if session_id_ok(session_id) { return 1; } else { return 2; }"),
    ("skip-last-input", "if len(last) > 0 { return 2; }", "if len(last) > 0 { return 0; }"),
    ("clip-one-early", "if units <= 200 { clip = next; }", "if units < 200 { clip = next; }"),
    ("lose-stopfailure", 'if string_eq(name, "stopfailure") { return 7; }', 'if string_eq(name, "stopfailure") { return 0; }'),
    ("no-cli-reset", "if set_cli { next_started = 1; }", "if set_cli { next_started = started; }"),
    ("every-prompt-first", "started != 2 && set_last;", "set_last;"),
    ("empty-removal-invisible", "last_changed = has_last;", "last_changed = false;"),
    ("always-change-done", "|| (done_set && (!has_done || !string_eq(done_at, now)));", "|| done_set;"),
    ("reject-query-limit", "utf16_units(query) > 200", "utf16_units(query) >= 200"),
    ("reject-since-limit", "utf16_units(since) <= 200;", "utf16_units(since) < 200;"),
    ("reject-target-limit", "if len(names) > 500 { return", "if len(names) >= 500 { return"),
    ("reject-name-limit", "utf16_units(name) > 255", "utf16_units(name) >= 255"),
    ("keep-duplicates", "if added { out = vec_push::<i64>(move out, i); }", "out = vec_push::<i64>(move out, i);"),
)


def fixtures(seed, trials):
    for name in EVENTS + ("UnknownEvent",):
        split = re.sub(r"(?<!^)(?=[A-Z])", "_", name)
        for spelling in (name, name.lower(), split.lower(), split.upper().replace("_", "-"),
                         " \t" + " _-".join(name) + "\r\n\f\v"):
            yield "parse", {"hook_event_name": spelling}
    for raw in ("", " _\t-", "User\u00a0PromptSubmit", "\u212aELVIN", 7, False, {}, ["Stop"]):
        yield "parse", {"type": raw, "session_id": "one", "prompt": "go"}
    for session in (None, "", False, "a" * 200, "a" * 201, "_-AZ09", "한", "x\n", "bad id"):
        for alias in ("session_id", "sessionId", "thread-id"):
            base = {alias: session, "type": "stop"}
            if alias == "session_id":
                base["sessionId"] = "fallback"
            yield "parse", base
    for prompt in (None, "", 0, "first", " "):
        for last in (None, "", "second", []):
            yield "parse", {"hookEventName": "UserPromptSubmit", "prompt": prompt,
                            "input-messages": ["earlier", last]}
    for value in (None, 22, [], {}, "session_start"):
        yield "parse", value

    for name, state, started, permission in product(EVENTS + ("Unknown",), STATES, (None, False, True), FLAGS):
        before = {"cliSession": "old", "lastPrompt": "go", "doneAt": "now", "stateAt": "earlier"}
        if state is not None:
            before["state"] = state
        if started is not None:
            before["started"] = started
        event = {"name": name.lower(), "session": "new", "prompt": " go",
                 "notification": "permission_prompt" if permission else "other"}
        yield "apply", event, before, "now"

    prompts = ("", " \r\t\n", "\ufeff\u00a0\n\u3000hi\u2029", "one\ntwo", "a" * 199 + "😀b",
               "a" * 198 + "😀b", "😀" * 100, "😀" * 101, "a" * 200, "a" * 201,
               "\u0085", "\u2028x", "a" * 199 + " x", "\u2028\n \t\nhi")
    for prompt, last in product(prompts, (None, "", "one", "a" * 199)):
        before = {"state": "working", "started": True}
        if last is not None:
            before["lastPrompt"] = last
        yield "apply", {"name": "userpromptsubmit", "prompt": prompt}, before, "now"
    for session in ("", "same", "new"):
        yield "apply", {"name": "sessionstart", "session": session}, {"cliSession": "same", "state": "waiting"}, "now"
    yield "apply", {"name": "stop"}, {"state": "waiting"}, "now"

    for field, values in {
        "query": ("a" * 200, "a" * 201, "😀" * 100, "😀" * 100 + "x", "\u00a0hi\u2028", " \t hi \v\f", None, 1),
        "source": ("", "attachment", "result", "changed", "Attachment", None, True),
        "kind": ("a" * 20, "a" * 21, "😀" * 10, "😀" * 10 + "a", None),
        "since": ("", " ", "a" * 200, "a" * 201, "😀" * 100, "😀" * 101, None, False),
        "hideBroken": (*FLAGS, 1, None),
        "unused": (*FLAGS, "false", None),
        "forRestart": (*FLAGS, {}, None),
    }.items():
        for value in values:
            yield "filter", {field: value}
    keys = ("query", "source", "kind", "hideBroken", "unused", "forRestart")
    for offset in range(len(keys)):
        yield "filter", dict.fromkeys(keys[offset:], None)
    yield "filter", None
    yield "filter", []

    for session, attachment in (("", ""), ("ABC", "DeF"), ("A/B", "C/D"), ("ÉK", "İΣ"), ("한😀", "")):
        yield "key", session, attachment

    uuid = "abcdef00-1234-4321-ffff-0123456789ab"
    base = {"sessionId": uuid, "attachmentId": uuid, "name": "first"}
    dup = {"sessionId": uuid.upper(), "attachmentId": uuid.upper(), "name": "second"}
    distinct = [{**base, "attachmentId": f"abcdef00-1234-4321-ffff-{i:012x}"} for i in range(501)]
    for payload in (None, [], [base], [base, dup], [dup, base], [base] * 500, [base] * 501,
                    distinct[:500], distinct, [base, distinct[0], dup, distinct[1]],
                    [None] * 501, [base, {**dup, "name": ""}], [{}], [False]):
        yield "targets", payload
    for name in ("", "a" * 255, "a" * 256, "😀" * 127 + "x", "😀" * 128, None):
        yield "targets", [{**base, "name": name}]
    for bad_id in ("", uuid + "\n", uuid.replace("-", ""), uuid.replace("f", "g"), uuid[:-1], None):
        for key in ("sessionId", "attachmentId"):
            yield "targets", [base, {**base, key: bad_id}]
    yield "unequal",

    rng = random.Random(seed)
    alphabet = ("a", "A", "_", "-", "\t", " ", "\n", "\u00a0", "한", "😀", "É", "\0")

    def word():
        return "".join(rng.choices(alphabet, k=rng.randrange(20)))

    for _ in range(trials):
        name = rng.choice(EVENTS).lower()
        yield "parse", {"type": rng.choice([name, word()]), "session_id": word(),
                        "sessionId": "valid", "input-messages": [word(), word()]}
        terminal = rng.choice([{}, {"state": "working", "started": True, "lastPrompt": word()},
                               {"state": "waiting", "doneAt": "now"}])
        yield "apply", {"name": name, "prompt": word(), "session": "one"}, terminal, "now"
        yield "filter", dict(zip(rng.sample(keys, rng.randrange(len(keys) + 1)),
                                 rng.choices([None, True, "result", word(), "😀" * 100], k=len(keys))))
        yield "key", word(), word()
        yield "targets", rng.choices([base, dup, {**base, "name": word()},
                                      {**base, "attachmentId": word()}], k=rng.randrange(8))


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, encoding="utf-8", timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def prepare(work, args):
    lair = work / "lair"
    for source in SOURCES:
        target = lair / source
        target.parent.mkdir(parents=True, exist_ok=True)
        content = ((args.lair_copy / source).read_text(encoding="utf-8") if args.lair_copy
                   else run([os.getenv("GIT", "git"), "-C", LAIR, "show", f"{COMMIT}:{source}"]))
        target.write_text(content, encoding="utf-8")
    case_list = list(fixtures(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(case_list), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(case_list)


def compare(exe, fixture, directory, label, lanes):
    judge, wire, count = fixture
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    differences = []
    for lane, report in zip(lanes, json.loads(run([*judge, *outputs]))):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained, known {report['known']}", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False)[:650])
    return differences


def check_structure():
    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    if pruv != hand:
        raise RuntimeError(f"function order differs: {pruv} != {hand}")
    print(f"structure: {len(pruv)} functions in the same order, 0 differences", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=700, help="seeded trials across operations")
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    check_structure()
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness.replace("@OUTIMPL@", ""))
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", ("hand",))))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)

        def build(backend, root, directory):
            glue = ("impl Text for pruv::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }"
                    if backend == "llvm" else "")
            return common.build(compiler, compiler_run, "rs", backend, root, directory,
                                harness.replace("@OUTIMPL@", glue), "termhook",
                                ["--manifest", str(root.with_name("pruv.json"))])

        failed, clean = False, False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, directory)
                print(f"{label}: verified and built", flush=True)
                if fixture:
                    passed = not any(compare(exe, fixture, directory, label, ("hand", "pruv")))
                    failed |= not passed
                    if backend == "rust":
                        clean = passed
                if args.only in (None, "perf"):
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True

        if args.only in (None, "mutants"):
            if not clean:
                raise RuntimeError("mutants require a passing rs/rust baseline")
            root = ROOT.read_text()
            killed = 0
            for name, before, after in MUTANTS:
                if root.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / name
                directory.mkdir()
                mutant = directory / ROOT.name
                mutant.write_text(root.replace(before, after, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    exe = build("rust", mutant, directory)
                except RuntimeError as error:
                    if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                        print(f"mutant {name}: killed by verifier")
                        killed += 1
                        continue
                    raise
                killed += int(compare(exe, fixture, directory, f"mutant {name}", ("pruv",))[0] > 0)
            print(f"mutants: {killed}/{len(MUTANTS)} killed")
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
