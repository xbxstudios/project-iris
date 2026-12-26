#!/bin/bash
# Throwaway spike: run a lab page in an isolated headless Edge. Usage: edge.sh "query" secs [page]
J="$LOCALAPPDATA/IrisSpike"; read B K < <(python -I -c "import json,sys;u=json.load(open(sys.argv[1]));print(u['tailscale'].split('/?')[0],u['k'])" "$J/urls.json" | tr -d '\r')
N=iris-edge-$RANDOM$RANDOM; P=$(cygpath -w "/tmp/$N")
"/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" --headless=new --use-angle=d3d11 --enable-gpu --ignore-gpu-blocklist --no-first-run --user-data-dir="$P" --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding --use-fake-device-for-media-stream --use-fake-ui-for-media-stream --remote-debugging-port=${PORT:-0} "$B/${3-send}?k=$K&$1" >/dev/null 2>&1 &
sleep $2
powershell.exe -NoProfile -c "Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | ? { \$_.CommandLine -match '$N' } | % { Stop-Process -Id \$_.ProcessId -Force -EA SilentlyContinue }" >/dev/null 2>&1 </dev/null
sleep 1; rm -rf "/tmp/$N" 2>/dev/null
