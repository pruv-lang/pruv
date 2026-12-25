"""Start the jobs of a finished workflow run again that never got a runner. A job that ran and failed is left alone.

usage: rerun_lost_jobs.py OWNER/REPO RUN_ID [--dry-run]        (needs the gh CLI and, to rerun, actions: write)

GitHub cancels a job when no hosted runner picks it up; such a job has no runner, no steps and a "not acquired by
Runner" annotation. A job cancelled by a newer push has no such annotation, so it is not started again.
"""
import json
import subprocess
import sys

MAX_ATTEMPTS = 5
LOST = "was not acquired by Runner"
ROLLUP = "ubuntu-24.04"  # reports the other jobs, so it fails whenever one of them did not run; it reruns with them


def api(path, *extra):
    out = subprocess.run(["gh", "api", *extra, path], check=True, stdout=subprocess.PIPE).stdout
    return json.loads(out) if out.strip() else None


def is_lost(repo, job):
    if job["runner_id"] or job["steps"]:
        return False
    return any(LOST in (a["message"] or "") for a in api(f"repos/{repo}/check-runs/{job['id']}/annotations"))


def main(repo, run_id, dry_run):
    attempt = api(f"repos/{repo}/actions/runs/{run_id}")["run_attempt"]
    pages = api(f"repos/{repo}/actions/runs/{run_id}/jobs?per_page=100", "--paginate", "--slurp")
    bad = [j for p in pages for j in p["jobs"]
           if j["conclusion"] not in ("success", "skipped", "neutral") and j["name"] != ROLLUP]
    lost = [j for j in bad if is_lost(repo, j)]
    print(f"attempt {attempt}: no runner {[j['name'] for j in lost]}, "
          f"other failures {[j['name'] for j in bad if j not in lost]}")
    if not lost:
        return
    if attempt >= MAX_ATTEMPTS:
        print(f"giving up after {attempt} attempts")
        return
    # "rerun-failed-jobs" would repeat real failures too. Next to one, start a single lost job (GitHub accepts one
    # rerun of a run at a time); the end of that attempt starts this script again for the next one.
    path = f"runs/{run_id}/rerun-failed-jobs" if len(lost) == len(bad) else f"jobs/{lost[0]['id']}/rerun"
    print("POST", path)
    if not dry_run:
        api(f"repos/{repo}/actions/{path}", "--method", "POST")


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--dry-run"]
    if len(args) != 2:
        sys.exit(__doc__)
    main(*args, "--dry-run" in sys.argv)
