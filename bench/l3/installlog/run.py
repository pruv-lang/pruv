#!/usr/bin/env python3
"""Compare both ports against the pinned Lair TypeScript on both Pruv back ends."""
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
LAIR = Path("/Users/spica4345/Projects/lair")
SOURCE = Path("src/renderer/engine-install-view.ts")
COMMIT = "8bd72631"
NS = 'xmlns="http://schemas.microsoft.com/powershell/2004/04"'
OPEN = f'<Objs Version="1.1.0.1" {NS}>'

MUTANTS = {
    "waiting_negative": ("if update && waiting_terminals != 0 {", "if update && waiting_terminals > 0 {"),
    "crlf_priority": ('replace_literal(text, "_x000D__x000A_", "\\n")',
                      'replace_literal(text, "_x000A__x000D_", "\\n")'),
    "lone_surrogate": ("{ value = 65533; }", "{ value = 63; }"),
    "entity_amp": ('if at(text, i, "&amp;") { width = 5; }',
                   'if at(text, i, "&amp;") { width = 5; value = 63; }'),
    "nel_whitespace": ("text[i + 1] == 160 { return 2; }",
                       "(text[i + 1] == 160 || text[i + 1] == 133) { return 2; }"),
    "attribute_boundary": ("(i == 0 || !word(open[i - 1])) && at(open, i, key)",
                           "at(open, i, key)"),
    "self_closing_s": ("open < len(inner) && inner[open - 1] != 47", "open < len(inner)"),
    "cr_line_start": (" || text[i - 1] == 13", ""),
}


def run(args, env, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, env=env, input=payload,
                            encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rust_tool(name):
    return os.environ.get(name.upper()) or shutil.which(name) or Path.home() / ".cargo/bin" / name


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


def source_copy(directory, lair_copy, env):
    if lair_copy:
        return lair_copy.resolve() / SOURCE
    target = directory / SOURCE
    target.parent.mkdir(parents=True)
    target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"], env).stdout,
                      encoding="utf-8")
    return target


def block(inner, opening=OPEN):
    return opening + inner + "</Objs>"


def cases_for(seed, count):
    phases = [-(2**63), -2, -1, 0, 1, 2, 3, 4, 2**63 - 1]
    for phase, update, waiting in product(phases, (0, 1), (-(2**63), -1, 0, 1, 2**63 - 1)):
        yield "phase", phase, update, waiting
    for note, body, fields in product((0, 1), (0, 1), [
        ("", "", ""), ("", "", "fallback"), ("본문", "", "fallback"),
        ("", "note", "fallback"), ("x\r\n", "\ufeffy\x00", "different"),
    ]):
        yield "install", note, body, *fields
    for parts in [[], [""], ["one"], ["", "two"], ["one", ""], ["a", "", "c"],
                  [" ", "\x00"], ["한", "💡", "third"], ["a, b", "c"]]:
        for fallback in ("", "fallback ✨"):
            yield "searched", fallback, len(parts), *parts

    escapes = [
        "", "A", "한💡", "_x000D__x000A_", "_x000A_", "_x000D_", "_x000d_", "_x000a_",
        "_x000A_x000D__x000A_", "_x000D_x000A_", "&l_x000D_t;", "_x00_x000D_41_",
        "&amp;lt;", "_x0026_lt;", "&lt;&gt;&quot;&apos;&amp;", "&LT;&amp;amp;",
        "_x005F_x0041_", "_x005F__x0041_", "_X0041_", "_x004Z_", "_x12345_", "_x0000_",
        "_xD800_", "_xDc00_", "_xD83D__xDe42_", "_xDBFF__xDFFF_", "_xD800__xDC00_",
        "_xD800__x000D__xDC00_", "_xD800__x000A__xDC00_", "_xD800__xD801__xDC00_", "é_xdc00_é",
        "_x007F__x0080__x07FF__x0800__xFFFF_", "_xD7FF__xE000_", "_x000A__x000D_",
    ]
    for item in escapes:
        yield "unescape", item
        yield "readable", block("<S>" + item + "</S>")
    for item in [
        "", "A", "<Objs/>", "<Objs>plain</Objs>", "<ObjsX>" + block("<S>yes</S>"),
        "<Objs" + "\u0085" + OPEN[5:] + "<S>x</S></Objs>",
        block("<S>line</S>", OPEN.replace(" ", "\u00a0", 1)),
        block("<S>x</S>", OPEN.replace("Version", "aVersion")),
        block("<S>x</S>", OPEN.replace("Version", "한Version")),
        block("<S>x</S>", OPEN.replace("xmlns", "_xmlns")),
        block("<S>&lt;</S>", OPEN.replace("/04", "/05")),
        OPEN + "<S>x</S>", OPEN[:-1] + "<S>x</S></Objs>", block("<S>one</S>") * 2,
        OPEN + "<S>a</S>" + block("<S>b</S>") + "</Objs>",
        block('<Obj S="progress"><S>drop</S></Obj><S>keep</S>'),
        block('<Obj\u2002S="progress">drop</Obj><S>keep</S>'),
        block('<Obj aS="progress">keep</Obj><S>x</S>'),
        block('<Obj éS="progress">drop</Obj>'),
        block('<Obj S="progress">missing close<S>x</S>'),
        block('<Obj S="progress"/><S>x</S></Obj><S>y</S>'),
        block('<ObjS S="progress">keep</ObjS>'),
        block("<S/><S />tail</S>"), block("<S /><S attr='x'>ok</S>"),
        block("<S\u2028N='x'>line</S><S>second</S>"),
        block("<S\u0085N='x'>line</S>"), block("<S>unterminated"),
        block("<S></S><S></S><S>x</S>"), block("<S></S><S>x</S><S></S>"),
        block("<left<S>body</S>right>"), block("</S><Z> \u2000 </Z>"),
        block("<S>ok</S> remainder &lt;"), block("&lt;X&gt;"), block("<" + "missing"),
        block("<S>_xD800_</S><S>_xDC00_</S>"), block("_x000D_<S>x</S>"),
        "#< CLIXML", " \t#< CLIXML \t\r\nx", "x\r#< CLIXML\r#< CLIXML\ry",
        "#< CLIXML #< CLIXML\nx", "x #< CLIXML\ny", "x\u2028\t#< CLIXML\u2029#< CLIXML\ny",
        "x\u0085#< CLIXML\ny", "x\n#< CLIXMLsuffix\nz", "x\r\r\ny", "x\r\n\n\r\n\r\ny",
        block("<S>a</S><S></S><S></S><S>b</S>"), "\u0085 A \u0085",
    ]:
        yield "readable", item
    for space in ["\t", "\n", "\v", "\f", "\r", " ", "\xa0", "\u1680",
                  *(chr(x) for x in range(0x2000, 0x200b)), "\u2028", "\u2029",
                  "\u202f", "\u205f", "\u3000", "\ufeff", "\x85", "\u180e", "\u200b"]:
        yield "readable", space + "A" + space
        yield "readable", block(space + "<S>ok</S>", OPEN.replace(" ", space, 1))
        yield "readable", space

    rng = random.Random(seed)
    fragments = escapes + [
        "plain", "💡", "\ufeff", "\u0085", "\u2028", "\u2029", "\u3000", "\r", "\n", "\r\n",
        "\t", "\0", " #< CLIXML", "_x", "000D_", "lt;", ";", "<", ">", "x000A_",
        "<S>", "<S />", "</S>", "<S\u2000N='n'>", "<Obj S=\"progress\">", "</Obj>", OPEN,
        "</Objs>", 'Version=', NS, "</Z>", "<Z>", block("<S>&amp;lt;</S>"), " ",
    ]

    def sample(limit):
        return "".join(rng.choices(fragments, k=rng.randrange(limit)))

    for index in range(count):
        kind = index % 6
        if kind == 0:
            yield "unescape", sample(24)
        elif kind == 1:
            yield "readable", sample(32)
        elif kind == 2:
            yield "readable", sample(4) + block(sample(10)) + block("<S>" + sample(8) + "</S>")
        elif kind == 3:
            yield "install", rng.randrange(2), rng.randrange(2), sample(6), sample(6), sample(6)
        elif kind == 4:
            parts = [sample(5) for _ in range(rng.randrange(7))]
            yield "searched", sample(5), len(parts), *parts
        else:
            yield "phase", rng.choice(phases), rng.randrange(2), rng.choice(phases)


def wire(case):
    op, *args = case
    return " ".join([op, *(a.encode().hex() or "-" if isinstance(a, str) else str(a) for a in args)]) + "\n"


def compare(exe, lane, payload, expected, env):
    results = run([exe, lane], env, payload).stdout.splitlines()
    if len(results) != len(expected):
        raise RuntimeError(f"{lane}: got {len(results)} result lines, expected {len(expected)}")
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, results)) if want != got]


def smoke(exe, backend, rounds, env):
    xml = '#< CLIXML\r\n' + block('<Obj S="progress">drop</Obj><S>한글 &amp; _xD83D__xDE42_</S>')
    plain = "installer output: packages checked and ready.\r\n"
    cells = [
        ("readable_tail L", ("readable", xml * (65536 // len(xml.encode()))), 30),
        ("readable_tail plain L", ("readable", plain * (65536 // len(plain))), 30),
        ("unescape_clixml M", ("unescape", "x_x000D__x000A_&amp;_xD83D__xDE42_한" * 128), 200),
    ]
    for label, case, repeats in cells:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            order = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            rows = {}
            for lane in order:
                result = run([exe, lane, repeats], env, wire(case))
                samples[lane].append(float(result.stderr))
                rows[lane] = result.stdout
            if rows["hand"] != rows["pruv"]:
                raise RuntimeError(f"{backend} {label}: perf payload mismatch")
        hand, pruv = (statistics.median(samples[lane]) for lane in ("hand", "pruv"))
        print(f"{backend} {label}: hand {hand:.0f} ns, Pruv {pruv:.0f} ns, {pruv / hand:.2f}x", flush=True)


def proof_rejected(error):
    try:
        diagnostics = [json.loads(line) for line in error.splitlines() if line.strip()]
    except ValueError:
        return False
    return bool(diagnostics) and all(d.get("stage") == "verify" and d.get("code") in {
        "assert", "requires", "ensures", "invariant_entry", "invariant_preserved", "decreases",
        "call_requires", "string_slice_range", "utf8_boundary", "arith_overflow", "index_oob",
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
        parser.error("--rounds >= 1 and --random >= 0 required")

    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    hand = (HERE / "hand/installlog.rs").read_text(encoding="utf-8")
    pattern = r"^(?:pub )?fn (\w+)"
    if re.findall(pattern, source, re.M) != re.findall(pattern, hand, re.M):
        raise RuntimeError("Runtime function order differs")

    failed = False
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        directory = Path(tmp)
        env = dict(os.environ, TMPDIR=tmp)
        compiler = compiler_path(env)
        if args.only != "perf":
            lair_source = source_copy(directory, args.lair_copy, env)
            cases = list(cases_for(args.seed, args.random))
            payload = "".join(map(wire, cases))
            rows = run(["node", HERE / "judge.mjs", lair_source], env, payload).stdout.splitlines()
            if len(rows) != len(cases):
                raise RuntimeError(f"Node returned {len(rows)} rows for {len(cases)} cases")
            expected, kd = zip(*(row.split("\t") for row in rows))
            counts = dict(Counter(case[0] for case in cases))
            print(f"{len(cases)} cases {counts}, KD-1 {kd.count('1')} UTF-16 results", flush=True)

        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            exe, diagnostic = build(compiler, backend, source, directory / backend, env)
            if not exe:
                print(f"{label} build failed:\n{diagnostic}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                smoke(exe, label, args.rounds, env)
                continue

            differences = {lane: compare(exe, lane, payload, expected, env) for lane in ("hand", "pruv")}
            total = sum(map(len, differences.values()))
            print(f"{label}: {total} unexplained differences "
                  f"(hand {len(differences['hand'])}, Pruv {len(differences['pruv'])})", flush=True)
            for lane, diffs in differences.items():
                for i, want, got in diffs[:5]:
                    print(f"  {lane}: {cases[i]!r} expected {want[:160]}, got {got[:160]}", flush=True)
            failed |= total != 0
            if args.only in (None, "mutants") and total == 0:
                outcomes = Counter()
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"Mutant site is not unique: {name}")
                    mutated = source.replace(old, new, 1)
                    mutant, diagnostic = build(compiler, backend, mutated, directory / f"{backend}-{name}", env)
                    if mutant:
                        outcome = "judge" if compare(mutant, "pruv", payload, expected, env) else "survived"
                    else:
                        outcome = "proof" if proof_rejected(diagnostic) else f"build failed: {diagnostic}"
                    outcomes[outcome] += 1
                    print(f"{label} {name}: {outcome}", flush=True)
                killed = outcomes["judge"] + outcomes["proof"]
                print(f"{label}: {killed}/{len(MUTANTS)} mutants killed "
                      f"({outcomes['judge']} judge, {outcomes['proof']} proof)", flush=True)
                failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
