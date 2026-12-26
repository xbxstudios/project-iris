# Throwaway: admin half of the name test, then the full spike removal. One prompt for both.
$log="$PSScriptRoot\results\nametest-admin.log"; $go="$PSScriptRoot\results\nametest.go"; $exe="$PSScriptRoot\target\release\nametest.exe"
[Console]::OutputEncoding=[Text.Encoding]::UTF8
"== admin" | Set-Content $log
& $exe admin 2>&1 | Add-Content $log
"READY1" | Add-Content $log
for($i=0;$i -lt 60 -and !(Test-Path $go);$i++){ Start-Sleep 1 }
"== camera services restarted" | Add-Content $log
Stop-Service FrameServerMonitor,FrameServer -Force -EA SilentlyContinue; Start-Sleep 1; Start-Service FrameServerMonitor -EA SilentlyContinue; Start-Sleep 3
& $exe list 2>&1 | Add-Content $log
"== remove" | Add-Content $log
& $exe remove 2>&1 | Add-Content $log
& "$PSScriptRoot\admin.ps1" remove
Get-Content "$env:PUBLIC\iris-spike-admin.log" | Add-Content $log
Remove-Item "$env:PUBLIC\iris-spike-admin.log" -EA SilentlyContinue
"DONE" | Add-Content $log
