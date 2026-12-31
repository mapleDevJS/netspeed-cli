#!/bin/bash
# After the main run: repeat 20 s runs with a longer HTTP timeout on every link where they failed.
# The default 10 s timeout covers a whole request, so long runs on slow links end in an error.
while systemctl is-active -q netspeed-lab-run; do sleep 10; done
[ -e /var/lab/done ] || exit 1   # main run did not finish: do not add to it
cd /tmp || exit 1
sed 's/"--duration", "20s"\]/"--duration", "20s", "--timeout", "60"]/; s/"ns-long": ns/"ns-long-t60": ns/' lab.py > lab-t60.py
mapfile -t L < <(python3 - <<'P'
import glob, gzip, json
bad = {f.split("/")[-2] for f in glob.glob("/var/lab/results/*/ns-long-0*.json.gz") if json.load(gzip.open(f))["exit"] != 0}
fast = [l for l in ("gigabit", "fibre") if l in bad]
slow = sorted(bad - set(fast))
for i in range(3): print(",".join(slow[i::3]))
print(",".join(fast))
P
)
go() { [ -n "$3" ] && python3 lab-t60.py --lane "$1" --cpus "$2" --links "$3" --tools ns-long-t60 --rounds 5 --out /var/lab/results; }
go 1 2,3 "${L[0]}" >/var/lab/t60-1.log 2>&1 &
go 2 4,5 "${L[1]}" >/var/lab/t60-2.log 2>&1 &
go 3 6,7 "${L[2]}" >/var/lab/t60-3.log 2>&1 &
wait
go 1 2,3,4,5,6,7 "${L[3]}" >/var/lab/t60-fast.log 2>&1
date -u +%FT%TZ >/var/lab/done-t60
