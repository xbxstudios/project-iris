# Interface checks, in two groups. Needs `pnpm dev` running, which also builds the phone page's script. Pictures and logs go to checks/out.
cd "$(dirname "$0")"; mkdir -p out
run() { n=$1; shift; (node "$@" > "out/$n.log" 2>&1; echo "exit $?" >> "out/$n.log") & }
run s1 states.mjs 1180x760; run s2 states.mjs 640x460; run s3 states.mjs 1920x1080
wait; run flows flows.mjs; run panels panels.mjs; run settings settings.mjs; run shortcuts shortcuts.mjs; run capture capture.mjs; run scenes scenes.mjs; run long long.mjs; run phone phone.mjs; run onboarding onboarding.mjs
wait; tail -n 4 out/*.log
