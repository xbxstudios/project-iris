#!/bin/bash
# Throwaway spike: same synthetic stream into WebView2 or Rust. Usage: wv-compare.sh rust|webview codec w h fps
cd "$(dirname "$0")"; Q="codec=$2&w=$3&h=$4&fps=$5"; echo "===== $1 $2 $3x$4@$5"
if [ $1 = webview ]; then ./target/release/wv-lab.exe recv 20 & sleep 3; bash edge.sh "$Q&secs=16&to=relay" 19; wait
else bash edge.sh "$Q&secs=16" 21; sleep 7; tail -1 results/summary.jsonl | tr ',' '\n' | grep -E "coded|decode_|assemble|arrival|decoded\"|gaps|size|n=" ; fi
grep '"kind":"sender"\|"kind":"error"' results/report.jsonl | tail -1
