# Installs, updates and removes a test copy of the app ("Iris Update Test") for real. Takes about 10 minutes the first time.
# Close Iris first. It uses keys of its own, never the real signing key.
set -e; cd "$(dirname "$0")"; mkdir -p out; O=$(pwd -W); cd ../apps/desktop
for k in test foreign; do [ -f "$O/$k.key" ] || pnpm tauri signer generate --ci -p "" -w "$O/$k.key" > /dev/null; done
node -e 'const fs=require("fs"),o=process.argv[1];fs.writeFileSync(o+"/out/test.json",JSON.stringify({productName:"Iris Update Test",identifier:"wtf.xbx.iris.updatetest",plugins:{updater:{pubkey:fs.readFileSync(o+"/test.key.pub","utf8").trim(),endpoints:["http://127.0.0.1:8791/latest.json"],dangerousInsecureTransportProtocol:true}}}))' "$O"
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$O/test.key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
for v in 0.1.0 0.2.0; do pnpm tauri build --config src-tauri/installer.json --config "$O/out/test.json" --config "{\"version\":\"$v\"}"; done
cp "../../target/release/bundle/nsis/Iris Update Test_0.2.0_x64-setup.exe" "$O/out/foreign"
env -u TAURI_SIGNING_PRIVATE_KEY pnpm tauri signer sign -f "$O/foreign.key" -p "" "$O/out/foreign" > /dev/null
node "$O/update.mjs"; node "$O/update.mjs" auto
