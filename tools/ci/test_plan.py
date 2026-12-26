#!/usr/bin/env python3
"""Checks of tools/ci/plan.py: the Windows "related change" rule and that no job is left without a run."""
import os
import unittest

import plan

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def names(system_plan):
    """Job names of one OS plan, as `build`, `unit` and shard names."""
    if system_plan == "none":
        return set()
    result = {s["name"] for s in system_plan["shards"]}
    return result | {job for job in ("build", "unit") if system_plan[job]}


ALL = plan.plan("manual")


class WindowsRule(unittest.TestCase):
    def check(self, verdict, *paths):
        for path in paths:
            self.assertEqual(plan.windows_change([path]), verdict, path)

    def test_related(self):
        self.check("run", "pruvc-rs/crates/pruv-core/src/proc_live.rs", "pruvc-rs/crates/pruv-core/src/napi.rs",
                   "pruvc-rs/crates/pruv-core/src/foreign_codegen/windows_pipe.rs",
                   "pruvc-rs/crates/pruv-core/src/codegen.rs", "pruvc-rs/crates/pruvc/src/link.rs",
                   "pruvc-rs/crates/pruv-proof/build.rs", "pruvc-rs/crates/pruv-core/Cargo.toml",
                   "pruvc/runtime.c", "stdlib/std.pruv", "tests/g10_proc/child.rs", "tests/g10_async/windows.py",
                   "tests/napi/check.py", "tests/runtime/g10p_run.pruv", "tests/run_all.py", "tests/iod/request.pruv",
                   "bridge/node/build.rs", "bridge/host/src/zone.rs", "bench/l0/decode_adapter/src/lib.rs",
                   ".github/workflows/ci.yml", ".github/actions/toolchain/action.yml", "tools/ci/plan.py",
                   ".gitattributes", "pruvc-rs/Cargo.lock", *plan.UNIT_READS)

    def test_unknown_runs(self):
        self.check("run", "pruvc-rs/crates/pruv-core/src/new_file.rs", "pruvc-rs/crates/new_crate/src/lib.rs",
                   "new_folder/file", "examples.rs")
        self.assertEqual(plan.windows_change(None), "run")
        self.assertEqual(plan.windows_change([]), "run")

    def test_unrelated(self):
        self.check("skip", "README.md", "docs/a.png", "examples/sum.pruv", "tests/golden/check.txt",
                   "tests/g9/proof/p01.pruv", "bench/l3/ocr/run.py", "bridge/ocr/src/lib.rs",
                   "pruvc-rs/crates/pruv-proof/src/infer.rs", "tools/quality/check.py")

    def test_one_related_path_decides(self):
        self.assertEqual(plan.windows_change(["examples/sum.pruv", "pruvc/runtime.c"]), "run")

    def test_cache_key_changes_move_windows_after_the_merge(self):
        for path in plan.NO_WINDOWS_CACHE:
            paths = [path, "pruvc-rs/crates/pruv-core/src/napi.rs"]
            self.assertEqual(plan.windows_change(paths), "later", path)
            self.assertEqual(plan.plan("pr", paths)["windows"], "none")
            self.assertEqual(names(plan.plan("merge", paths)["windows"]),
                             {"build", "unit", "proc", "napi", "engineimport", "host"})

    def test_a_new_z3_version_moves_windows_after_the_merge(self):
        self.assertEqual(plan.windows_change([plan.LOCK], new_z3=True), "later")
        self.assertEqual(plan.plan("pr", [plan.LOCK], new_z3=True)["windows"], "none")
        lock = '[[package]]\nname = "z3-src"\nversion = "1.2.3"\n'
        self.assertEqual(plan.z3_version(lock), "1.2.3")
        with open(os.path.join(ROOT, plan.LOCK), encoding="utf-8") as real:
            self.assertIsNotNone(plan.z3_version(real.read()))


class Plans(unittest.TestCase):
    def test_pull_request(self):
        related = plan.plan("pr", ["pruvc/runtime.c"])
        self.assertEqual(names(related["linux"]), {"build", "unit", "runtime-rust", "runtime-llvm", "run-all-rest",
                                                   "trace", "m3-rest", "engineimport", "host"})
        self.assertEqual(names(related["windows"]), {"build", "unit", "proc", "napi"})
        self.assertEqual(related["macos"], "none")
        self.assertEqual(plan.plan("pr", ["examples/sum.pruv"])["windows"], "none")
        self.assertEqual(set(plan.plan("pr", ["SPEC.md", "docs/x"]).values()), {"none"})
        self.assertEqual(names(plan.plan("pr", None)["linux"]), names(related["linux"]))

    def test_merge(self):
        result = plan.plan("merge", ["examples/sum.pruv"])
        self.assertEqual(names(result["macos"]), {"build", "runtime-rust", "runtime-llvm"})
        self.assertEqual(names(result["windows"]), {"build", "engineimport", "host"})

    def test_nightly_covers_every_job(self):
        nightly = plan.plan("nightly")
        for kind in ("pr", "merge"):
            for system, part in plan.plan(kind, None).items():
                self.assertLessEqual(names(part), names(nightly[system]), (kind, system))
        self.assertEqual(nightly, ALL)
        self.assertEqual(names(plan.plan("branch")["linux"]), names(ALL["linux"]) - {"nightly"})

    def test_jobs_that_succeeded_on_the_tree(self):
        done = {f"{system} / {name}" for system, part in ALL.items() for name in names(part)}
        self.assertEqual(set(plan.plan("nightly", done=done).values()), {"none"})
        left = plan.plan("nightly", done=done - {"windows / host", "macos / unit"})
        self.assertEqual(names(left["windows"]), {"build", "host"})  # the shard needs the binaries
        self.assertEqual(names(left["macos"]), {"unit"})
        self.assertEqual(left["linux"], "none")

    def test_events(self):
        self.assertEqual(plan.run_kind("push", "refs/heads/main"), "merge")
        self.assertEqual(plan.run_kind("push", "refs/heads/ci/x"), "branch")
        self.assertEqual(plan.run_kind("schedule", "refs/heads/main"), "nightly")
        self.assertEqual(plan.run_kind("workflow_dispatch", "refs/heads/main"), "manual")
        self.assertEqual(plan.run_kind("pull_request", "refs/pull/1/merge"), "pr")


if __name__ == "__main__":
    unittest.main()
