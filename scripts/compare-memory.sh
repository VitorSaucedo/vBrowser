#!/usr/bin/env bash
# Compares the memory use of two git refs of Vbrowser in the same scenario:
# open the same 8 sites as tabs from the command line, then sample memory
# while the browser sits idle. Runs alternate between the refs (A, B, A, B...)
# so network and system drift hit both alike.
#
# Usage: scripts/compare-memory.sh <ref-a> <ref-b> [runs]
#   runs                    runs per ref (default 3)
#   VB_DURATION=seconds     sampling time per run (default 90)
#   VB_PROFILE=release|debug Cargo build profile (default release)
#   VB_SITES=file           sites to open, one per line (default: 8 mostly
#                           ad-free sites below; scripts/sites/ has presets)
#
# Each ref is built in a temporary git worktree, so the working tree is left
# alone; Servo is reused from target/, only the vb-* crates recompile.
# The browser window opens and closes by itself: do not use it meanwhile.
# Results are also written to target/memory-<timestamp>.csv.

set -euo pipefail

if [[ $# -lt 2 ]]; then
  echo "usage: $0 <ref-a> <ref-b> [runs]" >&2
  exit 2
fi

readonly REF_A=$1 REF_B=$2 RUNS=${3:-3}
readonly DURATION=${VB_DURATION:-90} INTERVAL=5
readonly PROFILE=${VB_PROFILE:-release}
if [[ $PROFILE != release && $PROFILE != debug ]]; then
  echo "error: VB_PROFILE must be 'release' or 'debug', got '$PROFILE'" >&2
  exit 2
fi
DEFAULT_SITES=(
  https://servo.org
  https://en.wikipedia.org/wiki/Web_browser
  https://www.rust-lang.org
  https://developer.mozilla.org/en-US/docs/Web/HTML
  https://github.com/servo/servo
  https://news.ycombinator.com
  https://archlinux.org
  https://docs.rs/servo/0.9.0/servo/
)

# Sites from $VB_SITES, skipping blank lines and # comments.
if [[ -n ${VB_SITES:-} ]]; then
  mapfile -t SITES < <(grep -Ev '^[[:space:]]*(#|$)' "$VB_SITES")
  if [[ ${#SITES[@]} -eq 0 ]]; then
    echo "error: no sites in $VB_SITES" >&2
    exit 2
  fi
else
  SITES=("${DEFAULT_SITES[@]}")
fi
readonly SITES

repo=$(git rev-parse --show-toplevel)
work=$(mktemp -d)
csv="$repo/target/memory-$(date +%Y%m%d-%H%M%S).csv"
browser_pid=""

cleanup() {
  if [[ -n $browser_pid ]] && kill -0 "$browser_pid" 2>/dev/null; then
    kill "$browser_pid" 2>/dev/null || true
    wait "$browser_pid" 2>/dev/null || true
  fi
  for tree in "$work"/src-*; do
    [[ -d $tree ]] && git -C "$repo" worktree remove --force "$tree"
  done
  rm -rf "$work"
}
trap cleanup EXIT

# Builds <ref> into $work/bin-<slot>.
build() {
  local ref=$1 slot=$2 tree="$work/src-$2"
  echo "==> building $ref"
  git -C "$repo" worktree add --quiet --detach "$tree" "$ref"
  if ! grep -rq "startup_addresses" "$tree/crates/vb-app/src"; then
    echo "error: $ref cannot open addresses from the command line" >&2
    exit 1
  fi
  if [[ $PROFILE == release ]]; then
    (cd "$tree" && CARGO_TARGET_DIR="$repo/target" cargo build --quiet --release -p vb-app)
  else
    (cd "$tree" && CARGO_TARGET_DIR="$repo/target" cargo build --quiet -p vb-app)
  fi
  cp "$repo/target/$PROFILE/vbrowser" "$work/bin-$slot"
}

# Prints "<rss_kb> <pss_kb>" for a process.
sample() {
  local pid=$1 rss pss
  rss=$(awk '/^VmRSS:/ { print $2 }' "/proc/$pid/status")
  pss=$(awk '/^Pss:/ { print $2 }' "/proc/$pid/smaps_rollup")
  echo "$rss $pss"
}

# Runs one measurement and appends samples to the CSV.
measure() {
  local slot=$1 ref=$2 run=$3 elapsed=0
  echo "==> $ref, run $run/$RUNS (${DURATION}s)"
  # A temporary profile keeps runs independent of each other; refs that
  # predate the option skip it like any other option.
  "$work/bin-$slot" --temporary-profile "${SITES[@]}" >/dev/null 2>&1 &
  browser_pid=$!
  while (( elapsed < DURATION )); do
    sleep "$INTERVAL"
    elapsed=$(( elapsed + INTERVAL ))
    if ! kill -0 "$browser_pid" 2>/dev/null; then
      echo "error: the browser exited during $ref run $run" >&2
      exit 1
    fi
    read -r rss pss < <(sample "$browser_pid")
    echo "$ref,$run,$elapsed,$rss,$pss" >> "$csv"
  done
  kill "$browser_pid"
  wait "$browser_pid" 2>/dev/null || true
  browser_pid=""
}

mkdir -p "$repo/target"
echo "ref,run,seconds,rss_kb,pss_kb" > "$csv"
echo "==> ${#SITES[@]} sites${VB_SITES:+ from $VB_SITES}"
build "$REF_A" a
build "$REF_B" b
for (( run = 1; run <= RUNS; run++ )); do
  measure a "$REF_A" "$run"
  measure b "$REF_B" "$run"
done

# Per run: mean of the last 3 samples (settled) and the peak. Per ref: median
# of those over the runs.
echo
echo "Memory in MiB (settled = mean of the last 3 samples; median over $RUNS runs)"
awk -F, -v last="$(( DURATION / INTERVAL - 2 ))" '
  NR == 1 { next }
  {
    key = $1 SUBSEP $2
    if (!(key in seen)) { seen[key] = 1; order[++n] = key }
    if ($4 > peak[key]) peak[key] = $4
    if ($3 / 5 >= last) { rss[key] += $4; pss[key] += $5; count[key]++ }
  }
  function median(values, size,    i, j, t) {
    for (i = 1; i <= size; i++)
      for (j = i + 1; j <= size; j++)
        if (values[j] < values[i]) { t = values[i]; values[i] = values[j]; values[j] = t }
    return size % 2 ? values[(size + 1) / 2] : (values[size / 2] + values[size / 2 + 1]) / 2
  }
  END {
    printf "%-28s %12s %12s %12s\n", "ref", "RSS settled", "PSS settled", "RSS peak"
    for (i = 1; i <= n; i++) {
      split(order[i], parts, SUBSEP); ref = parts[1]
      if (!(ref in refs)) { refs[ref] = 1; names[++m] = ref }
      k = ++runs[ref]
      r[ref, k] = rss[order[i]] / count[order[i]] / 1024
      p[ref, k] = pss[order[i]] / count[order[i]] / 1024
      q[ref, k] = peak[order[i]] / 1024
    }
    for (i = 1; i <= m; i++) {
      ref = names[i]
      for (k = 1; k <= runs[ref]; k++) { a[k] = r[ref, k]; b[k] = p[ref, k]; c[k] = q[ref, k] }
      printf "%-28s %12.0f %12.0f %12.0f\n", ref, median(a, runs[ref]), median(b, runs[ref]), median(c, runs[ref])
    }
  }
' "$csv"
echo
echo "samples: $csv"
