#!/usr/bin/env bash
# Runs the open simulation jobs on this machine and sends the results back through git.
#
#   bash scripts/pc.sh            every job in research/pc_jobs/ that has no result yet
#   bash scripts/pc.sh <name>     one job (again, if it already ran)
#   bash scripts/pc.sh --watch    keep going: check for new jobs every few minutes and run
#                                 them as they arrive, until the window is closed (Ctrl+C)
#
# A job is research/pc_jobs/<name>.sh; it writes its files into $OUT
# (research/pc_results/<name>/). After each job the results are committed and pushed, so
# a stopped run loses at most the job in progress. With --watch, whatever is pushed to this
# branch runs here unattended for as long as the window stays open.
#
# (The whole script sits in braces so bash has read all of it before a pull replaces it.)
{
set -u
cd "$(dirname "$0")/.."
BRANCH=$(git rev-parse --abbrev-ref HEAD)
WAIT=${PC_WAIT:-180}
say() { echo "[pc $(date +%H:%M)] $*"; }
# Commits and merges made here are signed "pc-runner", so git needs no identity set up.
git() { command git -c user.name="pc-runner" -c user.email="pc-runner@localhost" "$@"; }

sync() { # pull, retrying a few times
  for i in 1 2 3; do git pull -q --no-rebase --no-edit origin "$BRANCH" && return 0; sleep 5; done
  say "git pull failed"; return 1
}
send() { # commit one job's results and push
  git add -f "research/pc_results/$1" || return 1
  git commit -q -m "PC results: $1" -- "research/pc_results/$1" || { say "nothing to commit for $1"; return 0; }
  for i in 1 2 3; do
    sync && git push -q origin "HEAD:$BRANCH" && { say "pushed results of $1"; return 0; }
    sleep 5
  done
  say "PUSH FAILED for $1 - results are committed locally; run 'git push' by hand"; return 1
}
open_jobs() {
  for f in research/pc_jobs/*.sh; do
    n=$(basename "$f" .sh)
    [ -e "research/pc_results/$n/DONE" ] || printf '%s ' "$n"
  done
}
run_jobs() { # run the named jobs, one after another
  needs_build=0
  for n in "$@"; do grep -q "^# no-build" "research/pc_jobs/$n.sh" || needs_build=1; done
  if [ $needs_build = 1 ]; then
    say "building the tools (quick when nothing changed)"
    cargo build --release --examples 2>&1 | tail -1
    if [ "${PIPESTATUS[0]}" != 0 ]; then say "BUILD FAILED - jobs not run"; return 1; fi
    for s in 5:run 6:run6; do # data folders for the Session 5 and 6 setups
      d=${s#*:}; mkdir -p "$d" && cp data/* "$d"/ 2>/dev/null; cp research/s${s%%:*}_setup/* "$d"/
    done
  fi
  for n in "$@"; do
    export OUT="research/pc_results/$n"
    rm -rf "$OUT"; mkdir -p "$OUT"
    say "job $n started"
    start=$(date +%s)
    if bash "research/pc_jobs/$n.sh" > "$OUT/log.txt" 2>&1; then status=ok; else status="failed ($?)"; fi
    echo "$status, $(( ($(date +%s) - start) / 60 )) min, $(nproc 2>/dev/null || echo ?) threads, $(git rev-parse --short HEAD)" > "$OUT/DONE"
    say "job $n: $(cat "$OUT/DONE")"; tail -3 "$OUT/log.txt"
    send "$n"
  done
}

if [ "${1:-}" = "--watch" ]; then
  [ -n "${PC_QUIET:-}" ] || say "watching for jobs every $((WAIT / 60)) min - close the window or press Ctrl+C to stop"
  if sync; then
    # results of an earlier job whose push failed go out now
    [ -z "$(git log --oneline "origin/$BRANCH..HEAD" 2>/dev/null)" ] || git push -q origin "HEAD:$BRANCH" && true
    jobs=$(open_jobs)
    if [ -n "$jobs" ]; then say "jobs to run: $jobs"; run_jobs $jobs; say "waiting for more jobs"; fi
  fi
  sleep "$WAIT"
  PC_QUIET=1 exec bash "$0" --watch # start afresh, so a pulled change to this script applies
fi

sync || exit 1
if [ $# -gt 0 ]; then jobs="$*"; else jobs=$(open_jobs); fi
[ -n "${jobs// /}" ] || { say "no open jobs"; exit 0; }
say "jobs to run: $jobs"
run_jobs $jobs
say "all done"
exit
}
