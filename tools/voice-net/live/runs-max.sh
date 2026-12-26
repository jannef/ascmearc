# runs-max.sh LIVE DATA THREADS... [-- WASM]: what many voices cost on several threads (README.md "Everything at the maximum").
# DATA: weights.bin, maidsown_*.song, performer.bin, breaths.bin. 10 s of music a run; the machine should have nothing else to do.
live=$1 data=$2; shift 2
threads=(); while [ $# -gt 0 ] && [ "$1" != -- ]; do threads+=("$1"); shift; done; wasm=$2
crowd() { "$live" crowd "$data/weights.bin" "$data"/maidsown_*.song "$@"; }
uptime
for t in "${threads[@]}"; do for v in 1 8 16 32 64 128; do [ "$t" -gt "$v" ] || crowd --voices $v --threads "$t"; done; done
most=${threads[${#threads[@]}-1]}
echo "eight in one step"; for t in 1 $most; do crowd --voices 96 --threads "$t" --together 8; done
echo "whole numbers"; for t in 1 $most; do for g in 1 8; do crowd --voices 96 --threads "$t" --together $g --whole 1; done; done
echo "each block at its own time, then eight at once"; for p in 1 8; do for t in "${threads[@]}"; do for v in 40 95 119; do crowd --voices $v --threads "$t" --paced $p; done; done; done
echo "smaller networks"; for n in 96 64; do crowd --voices 96 --threads 1 --nodes $n; done
"$live" rate "$data/weights.bin" "$data/maidsown_woglinde.song"
"$live" perform "$data/performer.bin" "$data/breaths.bin"
echo "a performer on each of $most threads"; for ((k = 0; k < most; k++)); do "$live" perform "$data/performer.bin" "$data/breaths.bin" 10 | cut -c1-170 & done; wait
if [ -n "$wasm" ]; then
  for v in 1 8 16 32 64 96 128; do node "$(dirname "$0")/wasm.mjs" "$wasm" "$data/weights.bin" "$data/maidsown_woglinde.song" $v | tail -1; done
fi
uptime
