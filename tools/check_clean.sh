#!/usr/bin/env bash
# Fail if the tree (or the given files) contains personal paths, private addresses, e-mail addresses
# or private links. Used by the pre-commit hook (.githooks/pre-commit) and CI (.github/workflows/clean.yml).
#
#   tools/check_clean.sh            scan the whole tree under the current directory
#   tools/check_clean.sh FILE...    scan only these files (pre-commit passes the staged files)
#
# Your own private patterns (host names, address ranges, folder names) go in an untracked local file: the file named
# by $CHECK_CLEAN_LOCAL, or check_clean.local in the .git directory of this clone (shared by its worktrees). One
# extended regular expression per line; "allow:REGEX" adds an allowed substring; blank lines and lines that start
# with # are skipped.
#
# Exit 0 = no findings, 1 = findings (printed as path:line:text), 2 = a file could not be read or another error.
set -u
export LC_ALL=C   # byte-wise: files with invalid UTF-8 are scanned too, not skipped as binary

patterns=(
  '/Users/[A-Za-z0-9._-]+/(Projects|Library|Documents|Desktop|Downloads)/'   # macOS home paths
  '/home/[A-Za-z0-9._-]+/'                                                     # Linux home paths
  'C:(\\|/)+Users(\\|/)+[A-Za-z0-9._-]+(\\|/)'                             # Windows home paths
  '[A-Za-z0-9._-]+@(10|172|192)\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}'          # ssh user@private-host
  '[A-Za-z0-9._%+-]+@(gmail|naver|daum|hanmail|outlook|hotmail|icloud|yahoo)\.(com|net)' # personal e-mail
)
# Allowed substrings: removed from the text before the patterns are checked again, so another finding on the
# same line is still reported. Reserved example names and synthetic fixtures.
allow='/Users/(me|x|ann|someone|user|you|alice|bob|u|dev|Dev|Perf|test|name)/[^[:space:]"'"'"'`:,;]*|/home/(me|x|u|user|you|test|dev|alice|bob|ann|someone|name|runner|a|q|ann_|projects|sessions)/|C:(\\|/)+Users(\\|/)+(u|Dev|dev|me|Me|x|user|a|test|name|runneradmin|someone|Ann)(\\|/)|[A-Za-z0-9._%+-]*@?example\.(com|org|net)'

local_file=${CHECK_CLEAN_LOCAL:-}
if [ -z "$local_file" ]; then
  common=$(env -u GIT_DIR git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || common=
  if [ -n "$common" ] && [ -f "$common/check_clean.local" ]; then local_file=$common/check_clean.local; fi
fi
if [ -n "$local_file" ]; then
  if [ ! -r "$local_file" ]; then
    echo "check_clean: cannot read the local pattern file $local_file" >&2
    exit 2
  fi
  while IFS= read -r line || [ -n "$line" ]; do
    case $line in
      ''|'#'*) ;;
      allow:*) allow="$allow|${line#allow:}" ;;
      *) patterns+=("$line") ;;
    esac
  done < "$local_file"
fi

args=()
for p in "${patterns[@]}"; do args+=(-e "$p"); done
tmp=$(mktemp) || exit 2
trap 'rm -f "$tmp"' EXIT
if [ "$#" -gt 0 ]; then
  grep -HnIE --null "${args[@]}" -- "$@" > "$tmp"
  rc=$?
  count=$#
else
  grep -rnIE --null "${args[@]}" --exclude-dir=.git --exclude-dir=target --exclude-dir=node_modules --exclude-dir=.venv . > "$tmp"
  rc=$?
  count=$(find . \( -name .git -o -name target -o -name node_modules -o -name .venv \) -prune -o -type f -print | wc -l | tr -d ' ')
fi
if [ "$rc" -gt 1 ]; then
  echo "check_clean: grep failed (exit $rc); a file is missing or unreadable" >&2
  exit 2
fi
# Each record is "path\0line:text". Strip allowed substrings from the text only, then re-check the patterns.
pat=$(IFS='|'; echo "${patterns[*]}")
CC_PAT="$pat" CC_ALLOW="$allow" perl -ne '
  BEGIN { $p = qr/$ENV{CC_PAT}/; $a = qr/$ENV{CC_ALLOW}/ }
  chomp; my ($f, $rest) = split /\0/, $_, 2; next unless defined $rest;
  my ($n, $t) = split /:/, $rest, 2; my $s = $t; $s =~ s/$a//g;
  if ($s =~ $p) { $f =~ s{^\./}{}; print substr("$f:$n:$t", 0, 240), "\n"; $hit = 1 }
  END { exit($hit ? 1 : 0) }' "$tmp"
status=$?
if [ "$status" -eq 0 ]; then
  echo "check_clean: 0 findings in $count files"
elif [ "$status" -eq 1 ]; then
  echo "check_clean: findings above (personal paths, private addresses, e-mails or private links)" >&2
else
  echo "check_clean: filter failed (exit $status)" >&2
  status=2
fi
exit "$status"
