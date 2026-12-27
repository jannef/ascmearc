# runs.sh LIVE DATA [WASM]: the runs behind the README's tables. The machine should have nothing else to do.
live() { echo "[$*]"; "$bin" time "$data/weights.bin" "$data"/maidsown_*.song "$@"; }
bin=$1 data=$2
for n in 1 3 12; do live --voices $n; done
live --voices 1 --cold
live --voices 12 --cold
live --voices 4 --copies 2
live --voices 6 --copies 1
live --voices 4 --shadows 2
live --voices 6 --shadows 1
for n in 48 72 96 208 288 416 576 1152; do live --nodes $n; done
live --voices 12 --nodes 72
[ $# -gt 2 ] || exit 0
for a in "1 0" "3 0" "12 0" "4 2" "6 1"; do node "$(dirname "$0")/wasm.mjs" "$3" "$data/weights.bin" "$data/maidsown_woglinde.song" $a | tail -1; done
