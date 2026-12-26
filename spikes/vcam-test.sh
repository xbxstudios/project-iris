#!/bin/bash
# Throwaway spike: one run of host + reader. Usage: vcam-test.sh gpu|cpu fps
cd "$(dirname "$0")/target/release"; T=$(mktemp)
./vcam-host.exe $1 $2 20 6 > "$T" 2>&1 & sleep 2.5
./vcam-host.exe read $2 14 $5
[ "$3" = dshow ] && ffmpeg -hide_banner -list_devices true -f dshow -i dummy 2>&1 | grep -i "(video)"
wait; echo "--- host"; cat "$T"; rm "$T"; echo "--- source log"; tail -${4:-14} /c/ProgramData/IrisSpike/source.log
