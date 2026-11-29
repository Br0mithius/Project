#!/usr/bin/env bash
# Runs the open simulation jobs on this machine and sends the results back through git.
#
#   bash scripts/pc.sh            every job in research/pc_jobs/ that has no result yet
#   bash scripts/pc.sh <name>     one job (again, if it already ran)
#
# A job is research/pc_jobs/<name>.sh; it writes its files into $OUT
# (research/pc_results/<name>/). After each job the results are committed and pushed, so
# a stopped run loses at most the job in progress. Start it by hand; nothing runs by itself.
set -u
cd "$(dirname "$0")/.."
BRANCH=$(git rev-parse --abbrev-ref HEAD)
say() { echo "[pc] $*"; }

sync() { # pull, retrying a few times
  for i in 1 2 3; do git pull --no-edit origin "$BRANCH" && return 0; sleep 5; done
  say "git pull failed"; return 1
}
send() { # commit one job's results and push
  git add -f "research/pc_results/$1" || return 1
  git -c user.name="pc-runner" -c user.email="pc-runner@localhost" \
    commit -q -m "PC results: $1" -- "research/pc_results/$1" || { say "nothing to commit for $1"; return 0; }
  for i in 1 2 3; do
    sync && git push -q origin "HEAD:$BRANCH" && { say "pushed results of $1"; return 0; }
    sleep 5
  done
  say "PUSH FAILED for $1 - results are committed locally; run 'git push' by hand"; return 1
}

sync || exit 1
if [ $# -gt 0 ]; then jobs="$*"; else
  jobs=""
  for f in research/pc_jobs/*.sh; do
    n=$(basename "$f" .sh)
    [ -e "research/pc_results/$n/DONE" ] || jobs="$jobs $n"
  done
fi
[ -n "${jobs// /}" ] || { say "no open jobs"; exit 0; }
say "jobs to run:$jobs"

needs_build=0
for n in $jobs; do grep -q "^# no-build" "research/pc_jobs/$n.sh" || needs_build=1; done
if [ $needs_build = 1 ]; then
  say "building the tools (quick when nothing changed)"
  cargo build --release --examples 2>&1 | tail -1 || { say "build failed"; exit 1; }
  for s in 5:run 6:run6; do # data folders for the Session 5 and 6 setups
    d=${s#*:}; mkdir -p "$d" && cp data/* "$d"/ && cp research/s${s%%:*}_setup/* "$d"/
  done
fi

for n in $jobs; do
  export OUT="research/pc_results/$n"
  rm -rf "$OUT"; mkdir -p "$OUT"
  say "job $n started $(date +%H:%M)"
  start=$(date +%s)
  if bash "research/pc_jobs/$n.sh" > "$OUT/log.txt" 2>&1; then status=ok; else status="failed ($?)"; fi
  echo "$status, $(( ($(date +%s) - start) / 60 )) min, $(nproc 2>/dev/null || echo ?) threads, $(git rev-parse --short HEAD)" > "$OUT/DONE"
  say "job $n: $(cat "$OUT/DONE")"; tail -3 "$OUT/log.txt"
  send "$n"
done
say "all done"
