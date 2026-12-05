#!/usr/bin/env python3
"""Check the hand Rust and Pruv ports against pinned Lair TypeScript."""
import argparse
from collections import Counter
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
PIECES = [
    ("src/logic/budget-display.ts", 19, 23,
     "/** 표시 분: 쓴 실행 시간 + 지금 소비 중인 구간(activeSince)부터 now(밀리초 시각)까지. */\n"
     "export function budgetShownMinutes(budget: RequestBudget, now: number): number {\n"
     "  const running = budget.activeSince ? Math.max(0, now - Date.parse(budget.activeSince)) : 0;\n"
     "  return Math.floor((budget.used.activeMs + (Number.isFinite(running) ? running : 0)) / 60000);\n"
     "}"),
    ("src/logic/budget-display.ts", 30, 50,
     "export function budgetDisplayParts(budget: RequestBudget, full: boolean, now: number): BudgetDisplay {\n"
     "  const { used, limits } = budget;\n"
     "  const unlimited = budget.unlimited === true;\n"
     "  const tools: BudgetPart = { kind: 'tools', used: used.tools };\n"
     "  const failures: BudgetPart = { kind: 'failures', used: used.failures };\n"
     "  const retries: BudgetPart = { kind: 'retries', used: used.retries };\n"
     "  const extra: BudgetPart[] = [];\n"
     "  if (full) extra.push(tools);\n"
     "  if (used.failures > 0) extra.push(failures);\n"
     "  if (full && used.retries > 0) extra.push(retries);\n"
     "  const parts: BudgetPart[] = [\n"
     "    { kind: 'time', used: budgetShownMinutes(budget, now), ...(unlimited ? {} : { limit: limits.timeMinutes }) },\n"
     "    { kind: 'delegations', used: used.delegations, ...(unlimited ? {} : { limit: limits.delegations }) },\n"
     "    { kind: 'commands', used: used.commands, ...(unlimited ? {} : { limit: limits.commands }) },\n"
     "    { kind: 'reviews', used: used.reviews, ...(unlimited ? {} : { limit: limits.reviews }) },\n"
     "    { kind: 'checks', used: used.checks, ...(unlimited ? {} : { limit: limits.checks }) },\n"
     "    ...extra,\n"
     "  ];\n"
     "  if (full) return { parts, hints: [] };\n"
     "  return { parts, hints: used.retries > 0 ? [tools, retries] : [tools] };\n"
     "}"),
    ("src/logic/budget-display.ts", 53, 55,
     "export function budgetDefaultSize(unit: Pick<BudgetUnit, 'defaultUnlimited'> | undefined): BudgetSize {\n"
     "  return unit?.defaultUnlimited ? 'unlimited' : 1;\n"
     "}"),
    ("src/renderer/speech-text.ts", 7, 7,
     "const HANGUL = /[ㄱ-ㆎ가-힣]/;"),
    ("src/renderer/speech-text.ts", 10, 12,
     "export function speechLangOfText(text: string): SpeechLang {\n"
     "  return HANGUL.test(text) ? 'ko' : 'en';\n"
     "}"),
    ("src/renderer/speech-text.ts", 15, 17,
     "export function speechLangOfUi(): SpeechLang {\n"
     "  return uiLanguage() === 'ko' ? 'ko' : 'en';\n"
     "}"),
    ("src/renderer/speech-text.ts", 20, 22,
     "export function speechLangForNotice(lastReply: string): SpeechLang {\n"
     "  return lastReply.trim() ? speechLangOfText(lastReply) : speechLangOfUi();\n"
     "}"),
    ("src/renderer/speech-text.ts", 25, 27,
     "export function speechLangOfSetting(setting: string | undefined): SpeechLang {\n"
     "  return setting === 'ko' || setting === 'en' ? setting : speechLangOfUi();\n"
     "}"),
    ("src/renderer/speech-text.ts", 29, 50,
     "const TEXT = {\n"
     "  ko: {\n"
     "    codeSkipped: '코드 생략.',\n"
     "    tableSkipped: '표 생략.',\n"
     "    link: '링크',\n"
     "    image: '이미지',\n"
     "    askNotice: '확인이 필요합니다. 화면에서 고르세요.',\n"
     "    failNotice: '요청이 끝나지 못했습니다. 화면에서 확인하세요.',\n"
     "    sample: '안녕하세요. 이렇게 읽어 드립니다.',\n"
     "    hint: (terms: string) => `이 대화의 용어: ${terms}.`,\n"
     "  },\n"
     "  en: {\n"
     "    codeSkipped: 'Code skipped.',\n"
     "    tableSkipped: 'Table skipped.',\n"
     "    link: 'link',\n"
     "    image: 'image',\n"
     "    askNotice: 'Your input is needed. Choose on screen.',\n"
     "    failNotice: \"The request didn't finish. Check the screen.\",\n"
     "    sample: 'Hi, this is how I will read.',\n"
     "    hint: (terms: string) => `Terms in this chat: ${terms}.`,\n"
     "  },\n"
     "} as const;"),
    ("src/renderer/speech-text.ts", 53, 53,
     "export const KO_VOICE_PROBE = '안녕';"),
    ("src/renderer/speech-text.ts", 55, 55,
     "export const speechText = (lang: SpeechLang) => TEXT[lang];"),
]
UI_STUB = """let ui = 'en';
function uiLanguage() { return ui; }
export function setUi(value: string) { ui = value; }
"""
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
MUTANTS = {
    "negative_floor": ("0 - (0 - sum + 59999) / 60000", "0 - (0 - sum) / 60000"),
    "checks_kind": ("out, 4, checks,", "out, 3, checks,"),
    "hint_limit": ("out, 5, tools, 0, 0, 1", "out, 5, tools, 1, 0, 1"),
    "absent_unit": ("if has_unit && default_unlimited {", "if default_unlimited {"),
    "hangul_upper": ("text[i + 2]);\n  return (12593 <= c && c <= 12686) || (44032 <= c && c <= 55203)",
                     "text[i + 2]);\n  return (12593 <= c && c <= 12686) || (44032 <= c && c < 55203)"),
    "nel_trim": ("text[i + 1] == 160", "(text[i + 1] == 160 || text[i + 1] == 133)"),
    "setting_ko": ('if has && string_eq(setting, "ko") {', 'if has && string_eq(setting, "KO") {'),
    "hint_punctuation": ('return string_push_str(move out, ".");', 'return string_push_str(move out, "!");'),
}


def run(args, env, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, env=env, input=payload,
                            text=True, capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rust_tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def compiler_path(env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    candidates = [REPO / "pruvc-rs/target/release/pruvc",
                  Path.home() / "Projects/pruv/pruvc-rs/target/release/pruvc"]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise RuntimeError("No prebuilt compiler found. Set PRUVC_RS.")


def link(out, env, *flags):
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    exe = out / "runner"
    run([rust_tool("rustc"), "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe


def build(compiler, backend, source, out, env):
    out.mkdir()
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source)
    llvm = backend == "llvm"
    command = [compiler, root, "--lib", HERE.parent / "lib", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        if not clang:
            raise RuntimeError("clang not found")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["--cfg", "pruv_llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(out, env, *flags), ""


def source_modules(work, copy, env):
    sources = {}
    blocks = []
    for path, start, end, expected in PIECES:
        if path not in sources:
            sources[path] = ((copy / path).read_text() if copy else run(
                ["git", "-C", "/Users/spica4345/Projects/lair", "show", f"{COMMIT}:{path}"], env).stdout).splitlines()
        lines = sources[path]
        block = expected.splitlines()
        hits = sum(lines[i:i + len(block)] == block for i in range(len(lines)))
        if hits != 1 or lines[start - 1:end] != block:
            raise RuntimeError(f"{COMMIT} source mismatch: {path}:{start}-{end} ({hits} matches)")
        blocks.append(expected)
    source = "\n\n".join(blocks) + "\n" + UI_STUB
    if source.count("Date.parse(") != 1:
        raise RuntimeError("Expected one Date.parse replacement")
    (work / "lair.ts").write_text(source)
    (work / "spec.ts").write_text(source.replace("Date.parse(", "isoParse(") + ISO_PARSE + "\n")
    print(f"Source: {len(blocks)} line blocks match {COMMIT} once each", flush=True)


JS_MAX = 8640000000000000
SPACE = [*range(9, 14), 32, 160, 5760, *range(8192, 8203), 8232, 8233, 8239, 8287, 12288, 65279]
HANGUL_EDGES = [0x3130, 0x3131, 0x318E, 0x318F, 0xABFF, 0xAC00, 0xD7A3, 0xD7A4]
SINCE = [None, "", "invalid", "1970-01-01", "1970-01-01T00:00:00.000Z",
         "1970-01-01T09:00:00+09:00", "2024-02-29", "1/2/2020", "2020-01-01T10:00Z",
         "0000-01-01T00:00:00+23:59", "9999-12-31T24:00:00Z", "2020-01-01T24:00:01Z"]
ACTIVE = [-2**48, -60001, -60000, -59999, -1, 0, 1, 59999, 60000, 60001, 2**48]
UI = [0, 1, -1, 2]
FLAGS = list(product(range(2), repeat=2))


def budget_case(op, full, unlimited, active, now, since, values=()):
    return [op, full, unlimited, active, now, int(since is not None), since or "", *values]


def cases_for(seed, count):
    rng = random.Random(seed)
    for full, unlimited in FLAGS:
        for sign, failures, retries in product((-1, 0, 1), repeat=3):
            values = [sign * n for n in range(1, 6)] + [failures, retries] + [sign * n for n in range(6, 11)]
            yield budget_case("parts", full, unlimited, -1, 0, "", values)
        yield ["default", full, unlimited]
    for active, now, since in product(ACTIVE, (-JS_MAX, -1, 0, 1, 59999, 60000, JS_MAX), SINCE):
        yield budget_case("minutes", 0, 0, active, now, since)
    spaces = "".join(map(chr, SPACE))
    boundaries = ["", "Latin", "😀", "😀한x", "𐀀", spaces, "a" * 4096]
    boundaries += [chr(c) for c in SPACE + HANGUL_EDGES + [0x85, 0x180E, 0x200B]]
    for s in boundaries:
        yield ["text", s]
        for ui in UI:
            for t in (s, spaces + s + spaces, s + "한"):
                yield ["notice", ui, t]
    for ui in UI:
        yield ["ui", ui]
        for setting in ("ko", "en", "KO", "auto", ""):
            for has in (0, 1):
                yield ["setting", ui, has, setting]
    for lang in range(2):
        for item in range(7):
            yield ["speech", lang, item]
        for terms in boundaries:
            yield ["hint", lang, terms]
    yield ["probe"]

    alphabet = "az\0\né中한😀" + spaces + "".join(map(chr, HANGUL_EDGES))
    for _ in range(count):
        full, unlimited = rng.choice(FLAGS)
        active = rng.choice(ACTIVE) if rng.randrange(2) else rng.randint(-2**48, 2**48)
        now = rng.choice([0, -1, 60000, -JS_MAX, JS_MAX, rng.randint(-JS_MAX, JS_MAX)])
        since = rng.choice(SINCE + [f"{rng.randrange(10000):04}-02-28T01:02:03.456-03:30"])
        values = [rng.randint(-100000, 100000) for _ in range(12)]
        values[5:7] = [rng.randint(-1, 1), rng.randint(-1, 1)]
        yield budget_case("parts", full, unlimited, active, now, since, values)
        yield budget_case("minutes", full, unlimited, active, now, since)
        yield ["default", full, unlimited]
        # Sample arbitrary Unicode scalars as well as concentrated boundary values.
        pool = alphabet if rng.randrange(2) else "az😀" + "".join(
            chr(cp) for cp in (rng.randrange(0x110000) for _ in range(16)) if not 0xD800 <= cp <= 0xDFFF)
        s = "".join(rng.choices(pool, k=rng.randrange(48)))
        ui = rng.choice(UI + [rng.randint(-100000, 100000)])
        yield ["text", s]
        yield ["ui", ui]
        yield ["notice", ui, s if rng.randrange(2) else "".join(rng.choices(spaces, k=rng.randrange(48)))]
        yield ["setting", ui, rng.randrange(2), rng.choice(["ko", "en", "KO", "auto", "", s])]
        yield ["speech", rng.randrange(2), rng.randrange(7)]
        yield ["hint", rng.randrange(2), s]
        yield ["probe"]


def wire(case):
    op, *args = case
    return " ".join([op, *(a.encode().hex() or "-" if isinstance(a, str) else str(a) for a in args)]) + "\n"


def compare(exe, lane, payload, expected, env):
    results = run([exe, lane], env, payload).stdout.splitlines()
    if len(results) != len(expected):
        raise RuntimeError(f"{lane}: got {len(results)} result lines, expected {len(expected)}")
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, results)) if want != got]


def smoke(exe, backend, rounds, env):
    for label, case, repeats in [
        ("speech_lang_of_text L", ["text", "Latin text. " * 8200], 100),
        ("budget_parts tiny", budget_case("parts", 0, 0, 0, 0, None, [0] * 12), 10000),
        ("speech_hint M", ["hint", 0, "term 한 " * 64], 10000),
    ]:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            order = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            for lane in order:
                result = run([exe, lane, repeats], env, wire(case))
                samples[lane].append(float(result.stderr))
        hand, pruv = (statistics.median(samples[lane]) for lane in ("hand", "pruv"))
        print(f"{backend} smoke {label}: hand {hand:.1f} ns, Pruv {pruv:.1f} ns, ratio {pruv / hand:.2f}x")


def proof_rejected(error):
    try:
        diagnostics = [json.loads(line) for line in error.splitlines() if line.strip()]
    except ValueError:
        return False
    return bool(diagnostics) and all(d.get("stage") == "verify" and d.get("code") in {
        "assert", "requires", "ensures", "invariant_entry", "invariant_preserved", "decreases",
    } for d in diagnostics)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1, --random >= 0")
    source = (HERE / "root.pruv").read_text()
    hand = (HERE / "hand/budgetvoice.rs").read_text()
    names = re.findall(r"^pub fn (\w+)", source, re.M)
    if not names or names != re.findall(r"^pub fn (\w+)", hand, re.M):
        raise RuntimeError("Public function order differs")
    print(f"Structure: {len(names)} public functions match in order", flush=True)
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=tmp, TZ="UTC")
        compiler = compiler_path(env)
        if args.only != "perf":
            source_modules(work, args.lair_copy, env)
            cases = list(cases_for(args.seed, args.random))
            counts = dict(Counter(c[0] for c in cases))
            case_path = work / "cases.json"
            case_path.write_text(json.dumps(cases))
            result = run(["node", HERE / "judge.mjs", work, case_path], env)
            pairs = [line.split("\t") for line in result.stdout.splitlines()]
            if len(pairs) != len(cases):
                raise RuntimeError("Node returned an unexpected number of results")
            expected = [spec for _, spec in pairs]
            kd = Counter(case[0] for case, (ts, spec) in zip(cases, pairs) if ts != spec)
            if kd.keys() - {"parts", "minutes"}:
                raise RuntimeError(f"Unexpected source/spec divergence: {kd}")
            payload = "".join(map(wire, cases))
        failed = False
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            exe, error = build(compiler, backend, source, work / backend, env)
            if not exe:
                print(f"{label} base build failed:\n{error}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                smoke(exe, label, args.rounds, env)
                continue
            diffs = {lane: compare(exe, lane, payload, expected, env) for lane in ("hand", "pruv")}
            total = sum(map(len, diffs.values()))
            print(f"{label}: {len(cases)} cases {counts}, {total} unexplained differences, KD-1 {dict(kd)}", flush=True)
            for lane, differences in diffs.items():
                for i, want, got in differences[:5]:
                    print(f"  {lane}: {str(cases[i])[:160]} expected {want[:160]}, got {got[:160]}")
            failed |= bool(total)
            if args.only in (None, "mutants") and not total:
                killed = 0
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"Mutant site is not unique: {name}")
                    mutant, diagnostic = build(compiler, backend, source.replace(old, new, 1),
                                               work / f"{backend}-{name}", env)
                    if mutant:
                        outcome = "judge" if compare(mutant, "pruv", payload, expected, env) else "survived"
                    else:
                        outcome = "proof" if proof_rejected(diagnostic) else f"build failed: {diagnostic}"
                    killed += outcome in ("judge", "proof")
                    print(f"{label} {name}: {outcome}", flush=True)
                print(f"{label}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
