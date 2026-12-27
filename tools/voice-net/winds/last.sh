#!/bin/bash
# The last round of winds and brass, from its lessons to its verdicts: README of ../brass, "The last round". One job at a time on the card, by TURNS (a queue's script: TURNS NAME WORDS...) or, without it, by a lock.
#   ROOT=... SINGER=.../python CURVES=.../python PLAY=... PATCHES=... bash last.sh ready      lessons and today's patch on single notes: the processor alone, before the turn
#   the same ... bash last.sh go                                                               all jobs, in order; called again it goes on where it was
# To stop at once: touch $LAST/STOP. It ends the job, whose state is saved every minute or so, and waits until the file is gone. What came out: $LAST/verdicts.txt.

NOISE=${NOISE-"--noise 3 --slowed 20"}  # <<< THE CURE, and the chance slowed to 20 Hz with it; the tuba 36 (`taught`): the coordinator's decisions of 27.12. Off: NOISE=${NOISE-""}

unset PAUSE_WHILE; export ROOT LAST=${LAST:-$ROOT/last} PLAY PATCHES OMP_NUM_THREADS=2
HERE=$(cd "$(dirname "$0")" && pwd); MEASURE=${MEASURE:-/dev/null/none}
one() { quiet; if [ -n "$STUDY" ]; then "$STUDY" "$@"; else flock "$ROOT/lessons.lock" "$@"; fi; }  # making lessons fills the memory: one at a time for the whole machine (STUDY: a script that sees to it)
V="nice -n 10 $SINGER -W ignore -I"; P="env CUDA_VISIBLE_DEVICES= nice -n 10 $CURVES -W ignore -I"; J="$P $HERE/last.py"; CALMED="$V $HERE/../clarinet/calm.py"
cd "$ROOT" && mkdir -p $LAST/{net,d,log,perf,use,done,patch} || exit 1
KINDS=${ONLY:-"clarinet flute oboe bassoon horn trumpet trumpet-plain trombone trombone-plain tuba"}

held() { while [ -e $LAST/STOP ]; do sleep 5; done; }
quiet() { while [ -e "$MEASURE" ]; do sleep 5; done; }  # the processor alone waits while someone measures; the card does not (the coordinator, 27.12)

# on the card when it is its turn, stopped at once when asked, and begun again with AGAIN
card() { # LOG AGAIN WORDS...
  local log=$1 again=$2 end more=; shift 2; export WATCH NAME NOISE LAST ROOT MEASURE SINGER CURVES
  while :; do
    held
    if [ -n "$TURNS" ]; then "$TURNS" "last-$(basename ${log%%.log*})" bash "$HERE/last.sh" turn $log "$@" $more
    else flock "$ROOT/performer.lock" bash "$HERE/last.sh" turn $log "$@" $more; fi
    end=$?; [ $end = 77 ] || return $end; more=$again
  done
}

turn() { # LOG WORDS...: one job, which has the card now
  local log=$1 p; shift
  while [ "$(nvidia-smi --query-gpu=memory.free --format=csv,noheader,nounits)" -lt 6000 ]; do [ -e $LAST/STOP ] && return 77; sleep 10; done
  "$@" >> $log 2>&1 & p=$!; echo $p > $LAST/pid
  while kill -0 $p 2>/dev/null; do
    [ -e $LAST/STOP ] && { kill $p; wait $p; return 77; }
    [ -n "$WATCH" ] && [ -z "$NOISE" ] && lost && { kill $p; wait $p; return 78; }
    sleep 2
  done; wait $p
}

draws() { # OUT CURVES WORDS... -- ID...: calm.py's play, by DRAWS draws into OUT/1, OUT/2, ...; CURVES: a folder of drawn curves, each draw its own, or -
  local out=$1 curves=$2 d words=(); shift 2; while [ "$1" != -- ]; do words+=("$1"); shift; done; shift
  for d in $(seq ${DRAWS:-8}); do $CALMED play "${words[@]}" $([ $curves != - ] && echo --curves $curves/$d) --draw $d $out/$d "$@" || return; done
}

lost() { # the stopping rule: farther off at 5,000 steps than the trial at 2,500
  awk -F, -v t="$(awk -F, '$1==2500{print $4}' $ROOT/$WATCH)" '$1==5000 && t && $4>t{f=1} END{exit !f}' $LAST/net/$NAME.csv 2>/dev/null
}

say() { echo "$(date '+%d.%m %H:%M')  $*" | tee -a $LAST/verdicts.txt; }
field() { $P -c "import sys; sys.path.insert(0, '$HERE'); import last; print(last.SOUND['$1'.removesuffix('-plain')].get('$2', ''))"; }

taught() { # NAME KIND SEED: LAST/net/NAME-rest.pt
  local kind=$2 again= NOISE=$NOISE; NAME=$1; [ $kind = tuba ] && NOISE=${NOISE/--slowed 20/--slowed 36}  # its first seed was taught so, and its two seeds stay a pair
  WATCH=$(field $2 watch); local net=$LAST/net/$NAME log=$LAST/log/$NAME.log
  if [ ! -e $net-rest.pt ]; then
    until [ -e $LAST/net/$kind.pt.0 ]; do held; sleep 20; done  # its lessons are still being made
    [ -e $net.state.pt ] && again=--resume
    card $log --resume nice -n 10 $SINGER -W ignore $HERE/../singer/train.py $LAST/net/$kind.pt $LAST/net $NAME free $3 --chance 8 --still 4 --movement 1 --reach --ceiling --steps ${STEPS:-10000} --memory 5 $NOISE $again
    case $? in 0) ;; 78) say "$NAME: FAILS, stopped: farther off at 5,000 steps than the trial at 2,500"; return 1 ;; *) say "$NAME: BROKEN OFF, see $log"; return 1 ;; esac
    cp $net.last.pt $net-taught.pt; WATCH=
    CALM=0 card $log "" $CALMED rest $net-taught.pt $LAST/net/$kind.pt $(field $kind rest) || { say "$NAME: no standing noises, see $log"; return 1; }
    mv $net-taught-rest.pt $net-rest.pt
  fi
}

control() { # the tuba with the noise's cure and, alike but for it, without: does the cure cost the starts it never learned?
  [ -e $LAST/done/control ] && return
  local n p; WATCH=
  taught tuba-3 tuba 3 & p=$!
  sleep 5; NOISE=${NOISE/--noise 3/} taught tuba-control tuba 3 || { wait $p; say "control: NOT JUDGED, see $LAST/log/tuba-control.log"; return; }
  wait $p || { say "control: NOT JUDGED, the tuba with the cure broke off"; return; }
  WATCH=; for n in tuba-3 tuba-control; do
    card $LAST/log/$n.log "" bash $HERE/last.sh draws $LAST/d/$n-starts - $LAST/net/$n-rest.pt $LAST/net/tuba.pt -- $(field tuba song) $(field tuba rest) uVn5 uIn5; done
  one $J control $LAST/d/tuba-3-starts $LAST/d/tuba-control-starts > $LAST/log/control.verdict 2>&1
  grep -q "control:" $LAST/log/control.verdict && touch $LAST/done/control || say "control: NOT JUDGED, see $LAST/log/control.verdict"
}

sound() { # KIND SEED: 0 if it passes
  local kind=$1; local log=$LAST/log/$1-$2.log net=$LAST/net/$1-$2
  [ -e $LAST/done/$1-$2 ] && return $(cat $LAST/done/$1-$2)
  taught $1-$2 $1 $2 || { echo 1 > $LAST/done/$1-$2; return 1; }
  WATCH=; local ids kept calm to l; ids="$(field $kind song) $($P -c "import sys; sys.path.insert(0, '$HERE'); import last; o = last.SOUND['$kind'.removesuffix('-plain')]; print(*o.get('other', ('', ''))[1:2])")"
  kept=$($P -c "import sys; sys.path.insert(0, '$HERE'); import last; print(*last.SOUND['$kind'.removesuffix('-plain')]['kept'].values())")
  for calm in 150 0; do to=$LAST/d/$NAME l=$log; [ $calm = 0 ] && { to=$to-plain; l=$log.plain; }
    [ -n "${ids// }" ] && CALM=$calm card $l "" bash $HERE/last.sh draws $to - $net-rest.pt $LAST/net/$kind.pt -- $ids
    DRAWS=1 CALM=$calm card $l "" bash $HERE/last.sh draws $to - $net-rest.pt $LAST/net/$kind.pt -- $kept; done
  one $J sound $NAME $kind $log $log.plain > $LAST/log/$NAME.verdict 2>&1; local end=$?
  grep -q "$NAME:" $LAST/log/$NAME.verdict || say "$NAME: NOT JUDGED, see $LAST/log/$NAME.verdict"
  one env CUDA_VISIBLE_DEVICES= $V $HERE/apart.py $kind $NAME=$net-rest.pt 2>&1 | grep "^apart\|Error" | while read -r l; do say "  $l"; done  # told, not judged
  echo $end > $LAST/done/$NAME; return $end
}

without() { # KIND SEED: the same seed without the noise's cure and nothing else changed; its tone and noise told apart. A control, never used in the game
  local name=$1-$2-without; [ -e $LAST/done/$name ] && return
  NOISE=${NOISE/--noise 3/} taught $name $1 $2 || return 1
  one env CUDA_VISIBLE_DEVICES= $V $HERE/apart.py $1 $name=$LAST/net/$name-rest.pt 2>&1 | grep "^apart\|Error" | while read -r l; do say "  $l"; done
  touch $LAST/done/$name
}

two() { # KIND: both seeds must pass; the better one is used. Trumpet and trombone hear a relative's music too; if that fails, both seeds without
  local kind=$1 k all=$1; [[ $kind = trumpet || $kind = trombone ]] && all="$kind $kind-plain"
  [ -e $LAST/done/$kind ] && return
  for k in $all; do
    if sound $k 3 && sound $k 4; then $J better $kind $k-3 $k-4; touch $LAST/done/$kind; return; fi
    say "$k: a seed failed"
  done
  say "$kind: FAILS, today's best stays"; touch $LAST/done/$kind
}

perform() { # NAME FAMILY SEED HOW: taught, and its kept songs played by the network each kind has now
  local name=$1 family=$2 log=$LAST/log/$1.log shared kind; shared=$([ $2 = winds ] && echo brass/shared-w || echo brass/shared-b)
  export FAMILY=$family HOW=$4
  if [ ! -e $LAST/perf/$name/run.json ]; then
    SHAPES=6 WATCH= card $log --resume nice -n 10 $CURVES -W ignore -I $HERE/teach.py train.py $shared $LAST/perf/$name --seed $3 --from clarinet/perf/1/best.pt ${MOST:+--most $MOST} $([ $family = brass ] && echo --without t34) $([ -e $LAST/perf/$name/state.pt ] && echo --resume) || { say "$name: BROKEN OFF, see $log"; return 1; }
  fi
  [ -e $LAST/perf/$name/moves.csv ] || one env CPU=4 $P $HERE/teach.py judge.py $shared test $LAST/perf/$name --draws 24 --csv $LAST/perf/$name/moves.csv >> $log 2>&1
  for kind in $($P -c "import sys; sys.path.insert(0, '$HERE'); import last; print(*last.FAMILY['$family']['kinds'])"); do
    local use ids s; use=$(cat $LAST/use/$kind 2>/dev/null || field $kind net); ids="$(field $kind song) $([ $kind = oboe ] && echo e72)"
    for s in $(seq ${DRAWS:-8}); do $P $HERE/perform.py draw $LAST/perf/$name $shared $s $LAST/perf/$name/curves/$s $ids >> $log 2>&1; done
    local calm; calm=$(cat $LAST/d/$(basename ${use%%-rest.pt*} 2>/dev/null).calm 2>/dev/null || echo 150)  # as its verdict said
    [ -n "$use" ] && CALM=$calm WATCH= card $log "" bash $HERE/last.sh draws $LAST/d/$name-$kind $LAST/perf/$name/curves $use -- $ids
  done
  $P -c "import sys; sys.path.insert(0, '$HERE'); import last; [print(*t) for t in last.FAMILY['$family']['told']]" | while read -r kind take place; do
    echo "== told $kind" >> $log; $P $HERE/perform.py loud $LAST/perf/$name $shared $place $take >> $log 2>&1; done
}

three() { # FAMILY
  local family=$1 h s; h=$(cat $LAST/how)
  [ -e $LAST/done/$family ] && return
  for s in 3 4 5; do perform $family-$s $family $s "$h" && one $J performer $family-$s $family > $LAST/log/$family-$s.verdict 2>&1
    grep -q "$family-$s:" $LAST/log/$family-$s.verdict 2>/dev/null || say "$family-$s: NOT JUDGED, see its log"; done
  $J choose $family $family-{3,4,5} && touch $LAST/done/$family
}

case $1 in
  turn) shift; turn "$@"; exit $? ;;
  draws) shift; draws "$@"; exit $? ;;
  perform) shift; perform "$@"; exit $? ;;  # a part alone, for a dry run
  control) control; exit $? ;;
  sound) shift; sound "$@"; exit $? ;;  # one seed alone
  without) shift; without "$@"; exit $? ;;
  ready)
    for k in ${ONLY:-clarinet horn trumpet trombone tuba}; do k=${k%-plain}; u=$(field $k net); [ -z "$u" ] || [ -d $LAST/was/$k/8 ] || one env CUDA_VISIBLE_DEVICES= $V $HERE/last.py was $k 2>&1 | grep Error; done
    for k in $KINDS; do [ -e $LAST/net/$k.pt.0 ] || CUDA_VISIBLE_DEVICES= one $V $HERE/last.py lessons $k 2>&1 | grep "minutes heard\|Error" ; done
    for k in flute oboe bassoon; do [ -e $LAST/patch/$k/$([ $k = flute ] && echo lVn5 || { [ $k = oboe ] && echo aVn5 || echo sVn5; }).npy ] || one $J patched $k 2>&1 | grep -i "breaths\|error"; done ;;
  go)
    exec 8>> $LAST/queue.lock; flock -n 8 || { echo "it runs already"; exit 1; }
    say "the round begins; the noise cure: ${NOISE:-off}"
    [[ " ${BRASS-tuba} " = *" tuba "* ]] && control  # first: others wait for its answer
    [ -e $LAST/how ] || { perform how-1 brass 3 1; perform how-0 brass 3 ""; $J how how-1 how-0; }
    for k in ${WINDS-clarinet flute oboe bassoon}; do two $k; done; three winds
    for k in ${BRASS-horn trumpet trombone tuba}; do two $k; done; three brass
    say "the round is over" ;;
  *) sed -n 2,6p "$0" ;;
esac
