#!/bin/bash
# Run bench/l3/<piece>/q_mutants.py for each piece given, in order, from the repo root, and print every report file it
# wrote between "QMUT_REPORT <piece> <path>" / "QMUT_END" lines so a lane job that streams only stdout returns them.
# Pieces whose runner needs a prebuilt rs/rust runner (codex, grok, opencode, mcp) run test_impl.py first.
# Usage: bash tools/qfuzz/mutants_lane.sh claude codex ...
cd "$(dirname "$0")/../.." || exit 2
for p in "$@"; do
  d=bench/l3/$p
  echo "==== piece $p ===="
  mark=$(mktemp); t0=$(date +%s)
  case $p in
    codex|grok|opencode|mcp)
      python3 $d/test_impl.py > /tmp/qmut_ti_$p.log 2>&1; echo "test_impl rc=$? (tail)"; tail -5 /tmp/qmut_ti_$p.log ;;
  esac
  (cd $d && python3 q_mutants.py) > /tmp/qmut_$p.log 2>&1
  echo "q_mutants rc=$? secs=$(( $(date +%s) - t0 ))"
  tail -40 /tmp/qmut_$p.log
  find $d/work -newer "$mark" \( -name report.json -o -name mutants.json \) 2>/dev/null | while read -r f; do
    echo "QMUT_REPORT $p $f"; cat "$f"; echo; echo "QMUT_END"
  done
  rm -f "$mark"
done
