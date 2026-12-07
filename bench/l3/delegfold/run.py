#!/usr/bin/env python3
"""Check the pinned pure parts of Lair delegation-result.ts (cache, auto-read, fold, shell target, activity runs) and run proof mutants and perf smoke."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

PIN = HERE / "lair-lines.json"
CELLS = ("cache_put", "auto_read", "display_target", "group_activity", "is_long")


def mutants(source):
    for name, old, new in (
        ("area_completed_ignored", "if !f.completed || !f.has_result", "if !f.has_result"),
        ("area_result_ignored", "|| !f.has_result ||", "||"),
        ("area_set_ignored", "|| !f.completed_at_set { return false; }", "{ return false; }"),
        ("area_write_included", "f.mode == DelegMode::Generate || f.mode == DelegMode::Check;", "f.mode == DelegMode::Generate || f.mode == DelegMode::Check || f.mode == DelegMode::Write;"),
        ("area_check_excluded", "f.mode == DelegMode::Generate || f.mode == DelegMode::Check;", "f.mode == DelegMode::Generate;"),
        ("get_miss_reports_hit", "        hit = true;", "        hit = false;"),
        ("get_drops_chars", "CacheRow { key: move moved, chars: chars });", "CacheRow { key: move moved, chars: 0 });"),
        ("put_replace_keeps_chars", "total = sub_chars(total, vec_get::<CacheRow>(rows, usize(at)).chars);", "total = total;"),
        ("put_replace_keeps_row", "        vec_drain::<CacheRow>(inout rows, at, at + 1);\n      }\n    }\n    None => {}\n  }\n  rows = vec_push::<CacheRow>(move rows, CacheRow { key: string_from(key)", "      }\n    }\n    None => {}\n  }\n  rows = vec_push::<CacheRow>(move rows, CacheRow { key: string_from(key)"),
        ("put_count_cap_51", "n - cut > 50", "n - cut > 51"),
        ("put_count_cap_49", "n - cut > 50", "n - cut > 49"),
        ("put_chars_cap_ge", "total > 2000000", "total >= 2000000"),
        ("put_chars_cap_late", "total > 2000000", "total > 2000001"),
        ("put_evict_keeps_chars", "total = sub_chars(total, vec_get::<CacheRow>(rows, cut).chars);", "total = total;"),
        ("put_new_chars_missing", "total = total + u64(chars);", "total = total;"),
        ("auto_tie_later_wins", "vec_get::<i64>(ats, index - 1) < rank", "vec_get::<i64>(ats, index - 1) <= rank"),
        ("auto_ascending", "vec_get::<i64>(ats, index - 1) < rank", "vec_get::<i64>(ats, index - 1) > rank"),
        ("auto_bad_date_negative", "None => { return 0; }", "None => { return -1; }"),
        ("auto_only_two", "if index < 3 {", "if index < 2 {"),
        ("auto_ignores_area", "if area_at(items, i) {", "if true {"),
        ("long_lines_13", "if lines > 12 { return true; }", "if lines > 13 { return true; }"),
        ("long_lines_11", "if lines > 12 { return true; }", "if lines > 11 { return true; }"),
        ("long_units_1199", "if units > 1200 { return true; }", "if units > 1199 { return true; }"),
        ("long_units_1201", "if units > 1200 { return true; }", "if units > 1201 { return true; }"),
        ("long_emoji_one_unit", "if c >= 240 { units = units + 1; }", "if c >= 241 { units = units + 1; }"),
        ("long_continuation_counted", "if c < 128 || c >= 192 {", "if true {"),
        ("ws_nbsp_missing", "if c == 194 && at + 1 < n && b[at + 1] == 160 { return 2; }", "if false { return 2; }"),
        ("ws_vt_cr_missing", "if c == 32 || (c >= 9 && c <= 13) { return 1; }\n  if c == 194 && at + 1 < n", "if c == 32 || (c >= 9 && c <= 10) { return 1; }\n  if c == 194 && at + 1 < n"),
        ("ws_three_byte_missing", "if c >= 225 && at + 2 < n {", "if c >= 255 && at + 2 < n {"),
        ("ws_bom_missing", "return c0 == 239 && c1 == 187 && c2 == 191;", "return false;"),
        ("ws_ideographic_missing", "if c0 == 227 { return c1 == 128 && c2 == 128; }", "if c0 == 227 { return false; }"),
        ("ws_line_separator_missing", "c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175", "c2 <= 138 || c2 == 175"),
        ("ws_back_nbsp_missing", "if end >= 2 && b[end - 2] == 194 && c == 160 { return 2; }", "if false { return 2; }"),
        ("shell_path_not_required", "return hi - lo == m || b[hi - m - 1] == 47;", "return true;"),
        ("shell_zsh_missing", 'if ends_with_at(s, lo, hi, "zsh") { m = 3; }', "if false { m = 3; }"),
        ("shell_bash_missing", 'else if ends_with_at(s, lo, hi, "bash") { m = 4; }', "else if false { m = 4; }"),
        ("option_c_not_required", "if r > q && b[r - 1] == 99 { return r; }", "if r > q { return r; }"),
        ("option_uppercase_accepted", "while r < n && b[r] >= 97 && b[r] <= 122", "while r < n && b[r] >= 65 && b[r] <= 122"),
        ("option_dash_not_required", "if at >= n || b[at] != 45 { return at; }", "if at >= n { return at; }"),
        ("quote_single_only", "(quote != 34 && quote != 39)", "quote != 39"),
        ("quote_inner_not_checked", "if ch == quote { return string_from(text); }", "if ch == 0 { return string_from(text); }"),
        ("quote_pair_len3", "te - p2 < 2", "te - p2 < 3"),
        ("no_trim_start", "let ts: usize = skip_ws(text, 0);", "let ts: usize = 0;"),
        ("no_trim_end", "let te: usize = trim_end(text, ts, n);", "let te: usize = n;"),
        ("option_gap_not_required", "if p2 == o || p2 >= te { return string_from(text); }", "if p2 >= te { return string_from(text); }"),
        ("group_started_not_merged", "return s == ActState::Started || s == ActState::Done;", "return s == ActState::Done;"),
        ("group_failed_merged", "return s == ActState::Started || s == ActState::Done;", "return s == ActState::Started || s == ActState::Done || s == ActState::Failed;"),
        ("group_current_output_ignored", "plain(acts, i) && plain(acts, first)", "plain(acts, first)"),
        ("group_first_output_ignored", "plain(acts, i) && plain(acts, first)", "plain(acts, i)"),
        ("group_kind_ignored", "  if vec_get::<ActFacts>(acts, first).kind != vec_get::<ActFacts>(acts, i).kind { return false; }\n", ""),
        ("group_state_ignored", "  if vec_get::<ActFacts>(acts, first).state != vec_get::<ActFacts>(acts, i).state { return false; }\n", ""),
        ("group_target_ignored", "return same_text(vec_get::<ActFacts>(acts, first).target, vec_get::<ActFacts>(acts, i).target);", "return true;"),
        ("group_failed_wrong_state", "vec_get::<ActFacts>(acts, i).state == ActState::Failed && failed", "vec_get::<ActFacts>(acts, i).state == ActState::Unknown && failed"),
        ("group_web_counted_as_command", "ActKind::Web => { return 4; }", "ActKind::Web => { return 3; }"),
        ("group_last_run_dropped", "  if run > 0 { rows = push_run(move rows, first, run); }\n  return ActOut", "  return ActOut"),
        ("group_new_run_counts_two", "first = i;\n      run = 1;", "first = i;\n      run = 2;"),
    ):
        yield name, old, new


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=1500)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def hexed(text):
    return "s" + text.encode("utf-8").hex()


WS = [" ", "\t", "\n", "\r", "\v", "\f", " ", " ", " ", " ", " ", " ", " ", " ", " ", "　", "﻿"]
NOT_WS = ["᠎", "​", "\u0085", "⁠", "⠀", "ㅤ", "­", "‐", "¡", "、"]
SHELLS = ["zsh", "bash", "sh", "/bin/zsh", "/usr/bin/bash", "./sh", "a/b/c/sh", "xsh", "zshx", "/bin/ksh", "dash", "/sh", "bash.", "ssh", "ésh", "é/sh", "/é/zsh", "bsh", "/bin/bash"]
OPTS = ["-c", "-lc", "-ec", "-lic", "-cl", "-l", "-C", "-Lc", "--c", "-", "-c1", "-1c", "-lcx", "c", "-xc", "-é", "-éc", "-ac", "-cc", "xc", "cc"]
BODIES = ["echo hi", "'echo hi'", "\"echo hi\"", "'a' && echo 'b'", "\"a\" && echo \"b\"", "'", "\"", "''", "\"\"", "'x\"y'", "\"x'y\"", "'é'", "cd /tmp && ls",
          "'a'b'", "'unterminated", "\"mixed'", "x'", "'x", " 'padded' ", "'it''s'", "-c 'x'", "'日本'", "' a b '", "'　'", "\"😀\"", "'a\nb'", "x"]


def display_texts(rng):
    texts = [
        "", " ", "zsh", "bash -c", "bash -c ", "bash -c x", "bash -c 'x'", "/bin/zsh -lc \"cd /tmp && ls\"", "sh -c 'echo hi'", "  bash   -c   'x'  ",
        "bash -c 'a' && echo 'b'", "bash -c \"it's\"", "bash -c ''", "bash -c \"\"", "bash -c '", "bash -c 'x\"y'", "bash -c x y", "bash -c x'",
        "bash -c 'x'", "bash　-c　'x'", "　bash -c 'x'　", "﻿bash -c 'x'", "bash -c 'x'﻿", "bash᠎-c 'x'", "bash -c​'x'",
        "bash -c 'x' ", "/usr/bin/env bash -c 'x'", "xbash -c 'x'", "/x/xbash -c 'x'", "a/zsh -c 'x'", "a/sh -ec 'x'", "bash -ec  'x y'", "bash -Cc 'x'",
        "bash --c 'x'", "bash - c 'x'", "bash -c  \t'x'", "bash -lc 'echo é 日'", "bash -c 'a''b'", "bash -c \"a\"\"b\"", "sh -c \"é\"", "sh -c '😀'",
        "sh -c ' '", "sh -c ' '", "sh -c '　x　'", "sh -c  'x'  extra", "sh -c x\n", "sh\n-c\n'x'", "sh -c 'x\n'", "sh -c\n'x\ny'",
    ]
    for _ in range(2600):
        ws = lambda lo=0, hi=3: "".join(rng.choice(WS) for _ in range(rng.randrange(lo, hi)))
        text = ws() + rng.choice(SHELLS) + ws(1 if rng.random() < 0.9 else 0, 3) + rng.choice(OPTS) + ws(1 if rng.random() < 0.9 else 0, 3) + rng.choice(BODIES) + ws()
        if rng.random() < 0.08:
            at = rng.randrange(len(text) + 1)
            text = text[:at] + rng.choice(NOT_WS + WS) + text[at:]
        texts.append(text)
    return texts


def long_texts(rng):
    texts = ["", "a", "a" * 1199, "a" * 1200, "a" * 1201, "a\n" * 11, "a\n" * 12, "a\n" * 13, "\n" * 11, "\n" * 12, "\n" * 13, "\r\n" * 30, "a" * 1199 + "\n" * 11, "a" * 1200 + "\n" * 11,
             "é" * 1200, "é" * 1201, "日" * 1200, "日" * 1201, "😀" * 600, "😀" * 601, "a" * 1199 + "😀", "a" * 1198 + "😀",
             "😀" * 599 + "ab", "😀" * 599 + "abc", "x" * 65536, "x\n" * 6 + "y" * 1190, "日\n" * 12, "日\n" * 11 + "日"]
    pool = ["a", "\n", "é", "日", "😀", " ", "\r", "\t"]
    for _ in range(600):
        count = rng.choice((5, 20, 100, 400, 1190, 1198, 1200, 1202, 600))
        weights = rng.choice(([8, 1, 1, 1, 1, 1, 1, 1], [4, 2, 1, 1, 1, 1, 1, 1], [2, 1, 2, 2, 2, 2, 1, 1], [20, 1, 0, 0, 1, 0, 0, 0]))
        texts.append("".join(rng.choices(pool, weights, k=count)))
    return texts


MODES = ["research", "generate", "command", "write", "check"]
DATES = ["2026-10-20T10:00:00Z", "2026-10-20T10:00:00.000Z", "2026-10-20T10:00:01Z", "2026-10-21", "1970-01-01T00:00:00Z", "1969-12-31T23:59:59Z", "Tue, 20 Oct 2026 10:00:00 GMT",
         "not a date", "2026-13-45", " ", "2026-10-20T10:00:00+09:00", "2026-10-20T01:00:00Z", "+275760-09-13T00:00:00.000Z", "-271821-04-20T00:00:00Z", "2026-02-30T00:00:00Z", "x"]


def auto_item(rng, *, area=None, date=None, status=None):
    return {"status": status or rng.choice(["completed"] * 5 + ["running", "failed", "stopped"]),
            "hasResult": rng.random() < 0.8, "completedAt": date if date is not None else rng.choice(DATES + [""]), "mode": rng.choice(MODES)}


def auto_cases(rng):
    def item(date, mode="research", status="completed", result=True):
        return {"status": status, "hasResult": result, "completedAt": date, "mode": mode}
    cases = [[], [item(DATES[0])], [item(DATES[0], status="running")], [item(DATES[0], mode="write")], [item(DATES[0], mode="command")], [item(DATES[0], result=False)], [item("")]]
    base = ["2026-10-20T10:00:0%dZ" % i for i in range(8)]
    cases.append([item(d) for d in base[:4]])
    cases.append([item(d) for d in reversed(base[:4])])
    cases.append([item(d) for d in base[:3]])
    cases.append([item(base[0])] * 5)
    cases.append([item(base[1]), item(base[0]), item(base[1]), item(base[0]), item(base[1]), item(base[2])])
    cases.append([item(d) for d in base])
    cases.append([item(base[5]), item(base[7]), item(base[6]), item("bad"), item(base[4]), item("")])
    cases.append([item("bad"), item("bad"), item("bad"), item("bad"), item("1970-01-01T00:00:00Z"), item("1969-12-31T23:59:59Z")])
    cases.append([item(d, mode=m) for d, m in zip(base, ["research", "write", "generate", "command", "check", "research", "write", "check"])])
    cases.append([item(d, status=s) for d, s in zip(base, ["completed", "running", "failed", "completed", "completed", "stopped", "completed", "completed"])])
    cases.append([item("+275760-09-13T00:00:00.000Z"), item("-271821-04-20T00:00:00Z"), item("2026-10-20T10:00:00Z"), item("1970-01-01T00:00:00Z")])
    for _ in range(700):
        cases.append([auto_item(rng) for _ in range(rng.choice((1, 2, 3, 4, 5, 6, 9, 14)))])
    for _ in range(30):
        cases.append([auto_item(rng, date=rng.choice(DATES[:3]), status="completed") for _ in range(rng.randrange(20, 120))])
    return cases


def cache_cases(rng):
    keys = ["k%d" % i for i in range(130)] + ["s1:d1:2026-10-20T10:00:00Z", "é", "", "a:b:c"]
    cases = [[]]
    cases.append([["P", "a", 5], ["G", "a"], ["G", "b"]])
    cases.append([["P", "k%d" % i, 1] for i in range(50)])
    cases.append([["P", "k%d" % i, 1] for i in range(51)])
    cases.append([["P", "k%d" % i, 1] for i in range(52)] + [["G", "k0"], ["G", "k1"], ["G", "k2"]])
    cases.append([["P", "k%d" % i, 1] for i in range(50)] + [["G", "k0"], ["P", "x", 1], ["G", "k0"], ["G", "k1"]])
    cases.append([["P", "a", 1000000], ["P", "b", 1000000]])
    cases.append([["P", "a", 1000000], ["P", "b", 1000000], ["P", "c", 1]])
    cases.append([["P", "a", 1000000], ["P", "b", 999999], ["P", "c", 1], ["P", "d", 1]])
    cases.append([["P", "a", 3000000]])
    cases.append([["P", "a", 3000000], ["P", "b", 1], ["P", "c", 0]])
    cases.append([["P", "a", 1], ["P", "b", 3000000]])
    cases.append([["P", "a", 5], ["P", "a", 7], ["P", "a", 0], ["G", "a"]])
    cases.append([["P", "a", 900000], ["P", "b", 900000], ["P", "a", 900000], ["P", "c", 900000], ["G", "a"], ["P", "d", 300000]])
    cases.append([["P", "a", 0], ["P", "b", 0], ["P", "a", 0], ["G", "b"]])
    cases.append([["P", "a", 1500000], ["P", "b", 1500000], ["G", "a"], ["P", "c", 10]])
    cases.append([["P", "k%d" % i, 40000] for i in range(60)])
    cases.append([["P", "k%d" % i, 40000] for i in range(60)] + [["P", "k%d" % (i % 7), 4000000] for i in range(5)])
    cases.append([["P", "k%d" % i, 4294967295] for i in range(4)])
    for _ in range(500):
        pool = keys[: rng.choice((2, 4, 8, 30, 60, 130, 134))]
        sizes = rng.choice(([1, 2, 5], [0, 1, 100000, 999999, 1000000, 1000001], [1, 40000, 80000], [3000000, 1, 500000], [10, 20, 30]))
        ops = []
        for _ in range(rng.choice((3, 10, 30, 60, 120, 250))):
            if rng.random() < 0.3:
                ops.append(["G", rng.choice(pool)])
            else:
                ops.append(["P", rng.choice(pool), rng.choice(sizes) if rng.random() < 0.8 else rng.randrange(0, 2500000)])
        cases.append(ops)
    return cases


GROUP_TARGETS = ["a.ts", "b.ts", "/bin/zsh -lc 'ls'", "bash -c \"x y\"", "", "a b", "é", "sh -c x", "cd x && ls"]


def act_entry(rng):
    return {"kind": rng.randrange(7), "tool": rng.choice(["Read", "Bash", "grep", ""]), "target": None if rng.random() < 0.2 else rng.choice(GROUP_TARGETS),
            "state": rng.choice([0, 1, 1, 1, 2, 3]), "output": rng.choice([None, None, None, None, "", "out"]), "exit": rng.choice([None, None, None, 0, 1, -1])}


def group_cases(rng):
    def act(kind=0, state=1, target="a.ts", output=None, exit=None, tool="Read"):
        return {"kind": kind, "tool": tool, "target": target, "state": state, "output": output, "exit": exit}
    cases = [[], [act()], [act(), act()], [act(), act(), act()], [act(state=0), act(state=0)], [act(state=2), act(state=2)], [act(state=3), act(state=3)],
             [act(state=0), act(state=1)], [act(kind=1), act(kind=0)], [act(target="a"), act(target="b")], [act(output="x"), act(output="x")], [act(), act(output="x")],
             [act(output="x"), act()], [act(exit=0), act(exit=0)], [act(), act(exit=0)], [act(exit=0), act()], [act(output="")] * 3, [act(target=None), act(target=None), act(target=None, tool="Bash")],
             [act(target=None, tool="a.ts"), act(target="a.ts")], [act(target="")] * 3, [act(target="bash -c 'ls'")] * 3, [act(target="bash -c 'ls'"), act(target="ls")],
             [act(state=2), act(), act(), act(state=2), act(state=2)], [act(kind=k) for k in range(7)], [act(kind=k % 7, state=k % 4, target="t%d" % (k % 3)) for k in range(30)],
             [act()] * 40, [act(), act(), act(output="o"), act(), act(), act(exit=2), act(), act(state=0), act(state=0)]]
    for _ in range(600):
        acts = []
        for _ in range(rng.choice((1, 2, 3, 5, 8, 15, 30, 45))):
            if acts and rng.random() < 0.6:
                last = acts[-1]
                acts.append({**last, "output": None if rng.random() < 0.85 else "o", "exit": None if rng.random() < 0.9 else 0, "state": last["state"] if rng.random() < 0.85 else rng.randrange(4)})
            else:
                acts.append(act_entry(rng))
        cases.append(acts)
    for _ in range(20):
        acts = []
        for _ in range(rng.randrange(150, 400)):
            acts.append({**acts[-1]} if acts and rng.random() < 0.7 else act_entry(rng))
        cases.append(acts)
    return cases


def generate():
    rng = Random(7120457)
    cases = []
    cases += [{"k": "cache", "ops": ops} for ops in cache_cases(rng)]
    cases += [{"k": "auto", "items": items} for items in auto_cases(rng)]
    cases += [{"k": "long", "text": text} for text in long_texts(rng)]
    cases += [{"k": "display", "text": text} for text in display_texts(rng)]
    cases += [{"k": "group", "acts": acts} for acts in group_cases(rng)]
    return cases


def case_line(case, item):
    kind = case["k"]
    if kind == "cache":
        fields = ["C", len(case["ops"])]
        for op in case["ops"]:
            fields += ["P", hexed(op[1]), op[2]] if op[0] == "P" else ["G", hexed(op[1])]
    elif kind == "auto":
        fields = ["A", len(item["facts"])]
        for f in item["facts"]:
            fields += [int(f["completed"]), int(f["hasResult"]), int(f["set"]), f["mode"], "N" if f["at"] is None else int(f["at"])]
    elif kind == "long":
        fields = ["L", hexed(case["text"])]
    elif kind == "display":
        fields = ["D", hexed(case["text"])]
    else:
        fields = ["G", len(item["facts"])]
        for a, f in zip(case["acts"], item["facts"]):
            fields += [a["kind"], a["state"], hexed(f["target"]), int(f["output"]), int(f["exit"])]
    return "\t".join(map(str, fields))


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    judged = [json.loads(line) for line in run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()]
    if len(judged) != len(cases):
        raise RuntimeError(f"Judge returned {len(judged)} results for {len(cases)} cases")
    expected = [item["out"] for item in judged]
    lines = [case_line(case, item) for case, item in zip(cases, judged)]
    return [{"k": case["k"], "line": line} for case, line in zip(cases, lines)], expected, "\n".join(lines) + "\n"


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


def build(backend, folder, source=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    geometry = True
    result = compile_pruv(root)
    if result.returncode:
        return None, geometry, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/delegfold.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, geometry, ""


def compare(executable, geometry, data, *, mutant=False):
    cases, expected, payload = data
    result = run([executable, "cases"], payload=payload, check=not mutant)
    if result.returncode:
        return [("crash", "runner stopped (harness consistency assert)", "", "")]
    actual = result.stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case["line"], want, hand))
        if pruv != want:
            differences.append(("pruv", case["line"], want, pruv))
    return differences


def cases_mode(scratch, data):
    cases, expected, _ = data
    counts = Counter(case["k"] for case in cases)
    failed = False
    for backend in ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, geometry, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, 0 hand-only, {len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Cases by kind (cache put/get scripts, auto-read item lists, is_long texts, display_target texts, activity lists):", dict(sorted(counts.items())))
    shelled = sum(1 for case, want in zip(cases, expected) if case["k"] == "display" and bytes.fromhex(want[1:]) != bytes.fromhex(case["line"].split("\t")[1][1:]))
    print("Total:", len(cases), "; display_target texts that change:", shelled, "; auto-read lists with a pick:", sum(1 for case, e in zip(cases, expected) if case["k"] == "auto" and not e.endswith("A")),
          "; activity lists with a merged run:", sum(1 for case, e in zip(cases, expected) if case["k"] == "group" and any(int(x.split(":")[1]) > 1 for x in e[1:].split("|")[0].split(",") if x)))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for backend in ("rust", "llvm"):
        killed = total = 0
        for name, old, new in mutants(source):
            total += 1
            if source.count(old) != 1:
                raise RuntimeError(f"Stale mutant {name}")
            executable, geometry, error = build(backend, scratch / f"{backend}-{name}", source.replace(old, new, 1))
            if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
                status = "killed by postcondition"
                killed += 1
            elif error:
                status = f"build failure (uncounted): {error}"
            else:
                diff = compare(executable, geometry, data, mutant=True)
                status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
                killed += bool(diff)
            print(f"rs/{backend} {name}: {status}", flush=True)
        print(f"rs/{backend} mutants killed: {killed}/{total}")
        failed |= killed != total
    return failed


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    command = [executable, "perf", cell, lane, rounds]
    if RSS:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command)
    if RSS:
        rss = [l.split()[-1] for l in result.stderr.splitlines() if "Maximum resident" in l]
        print(f"{cell} {lane}: max RSS {rss[0]} KB", flush=True)
    return tuple(map(int, result.stdout.split()))


def perf_mode(scratch, rounds, selected_backend, selected_cell, selected_lane):
    print(f"Perf smoke: {rounds} rounds, Pruv/hand; ns and Rust allocation count")
    for backend in (selected_backend,) if selected_backend else ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (selected_cell,) if selected_cell else CELLS:
            if selected_lane:
                ns, allocs, checksum = smoke_sample(executable, cell, selected_lane, rounds)
                print(f"rs/{backend} {cell} {selected_lane}: {ns} ns/{allocs} allocs; checksum={checksum}")
                continue
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds)
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"memory={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)


RSS = False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    global RSS
    RSS = args.rss
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell and --lane select perf runs")
    if args.lane and not (args.backend and args.cell):
        parser.error("--lane requires --backend and --cell")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".delegfold-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds, args.backend, args.cell, args.lane)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
