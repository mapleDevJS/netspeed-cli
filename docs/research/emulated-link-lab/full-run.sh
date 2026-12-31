#!/bin/bash
# Full lab run. Slow links share the machine in three lanes; fast links run alone.
cd /tmp || exit 1
OUT=/var/lab/results; T=ns-http,ns-raw,ns-probe,blip
lane() { # lane cpus link rounds-with-long rounds
    [ "$4" -gt 0 ] && python3 lab.py --lane "$1" --cpus "$2" --links "$3" --tools "$T,ns-long" --rounds "$4" --out $OUT
    [ "$5" -gt "$4" ] && python3 lab.py --lane "$1" --cpus "$2" --links "$3" --tools "$T" --first $(($4 + 1)) --rounds $(($5 - $4)) --out $OUT
}
(lane 1 2,3 cable 5 20; lane 1 2,3 lossy 5 20; lane 1 2,3 very-lossy 0 5) >/var/lab/lane1.log 2>&1 &
(lane 2 4,5 slow 5 20; lane 2 4,5 unsteady 5 20; lane 2 4,5 changing 0 5) >/var/lab/lane2.log 2>&1 &
(lane 3 6,7 distant 5 20; lane 3 6,7 bloated 5 20) >/var/lab/lane3.log 2>&1 &
wait
(lane 1 2,3,4,5,6,7 gigabit 5 20; lane 1 2,3,4,5,6,7 fibre 5 20; lane 1 2,3,4,5,6,7 multigig 0 5) >/var/lab/fast.log 2>&1
date -u +%FT%TZ >/var/lab/done
