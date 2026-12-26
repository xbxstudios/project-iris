# Throwaway spike: installs or removes everything that needs admin rights. Usage: admin.ps1 install|remove
param([Parameter(Mandatory)][ValidateSet('install','remove')]$Action)
$ErrorActionPreference='Stop'
$pf="$env:ProgramFiles\IrisSpike"; $pd="$env:ProgramData\IrisSpike"; $dll="$pf\vcam_source.dll"; $rule='Iris Spike (temporary)'
$out="$env:PUBLIC\iris-spike-admin.log"
try {
  Get-NetFirewallRule -DisplayName $rule -EA SilentlyContinue | Remove-NetFirewallRule
  if(Test-Path $dll){ (Start-Process regsvr32 "/s /u `"$dll`"" -Wait -PassThru).ExitCode | Out-Null; Stop-Service FrameServerMonitor,FrameServer -Force -EA SilentlyContinue; Start-Sleep 1; Remove-Item $dll -Force }
  if($Action -eq 'install'){
    New-Item -ItemType Directory -Force $pf,$pd | Out-Null
    icacls $pd /grant '*S-1-5-19:(OI)(CI)M' | Out-Null
    Copy-Item "$PSScriptRoot\target\release\vcam_source.dll" $dll
    $c=(Start-Process regsvr32 "/s `"$dll`"" -Wait -PassThru).ExitCode; if($c){ throw "regsvr32 exit $c" }
    New-NetFirewallRule -DisplayName $rule -Direction Inbound -Action Allow -Profile Private -Program "$PSScriptRoot\target\release\phone-lab.exe" -RemoteAddress LocalSubnet,100.64.0.0/10 | Out-Null
  } else { foreach($d in $pf,$pd){ if(Test-Path $d){ Remove-Item $d -Recurse -Force } } }
  "$Action ok" | Set-Content $out
} catch { "$Action failed: $_" | Set-Content $out }
