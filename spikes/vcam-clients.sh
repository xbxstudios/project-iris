#!/bin/bash
# Throwaway spike: reopening, DirectShow and simultaneous clients against one live camera.
cd "$(dirname "$0")/target/release"; T=$(mktemp -d); C="Iris Spike Camera (Windows virtuelle Kamera)"
./vcam-host.exe cpu 60 48 > $T/h 2>&1 & sleep 3
R(){ ./vcam-host.exe read 60 $1 $2 2>&1 | grep -E "^read|latency|Error"; }
D(){ ffmpeg -hide_banner -loglevel warning -stats -f dshow -i "video=$C" -t $1 -f null - 2>&1 | tr '\r' '\n' | grep -v '^$' | tail -2; }
echo "== CPU client opened 3 times"; for i in 1 2 3; do R 3; done
echo "== GPU client"; R 4 x
echo "== DirectShow client"; D 4
echo "== two DirectShow clients"; D 5 > $T/a & p1=$!; D 5 > $T/b & p2=$!; wait $p1 $p2; tail -n 3 $T/a $T/b
echo "== normal client, then a second in share mode"; R 7 > $T/a & p1=$!; sleep 2; SHARE=1 R 3 > $T/b; wait $p1; cat $T/a; echo "-- shared:"; cat $T/b
wait; grep source: $T/h
