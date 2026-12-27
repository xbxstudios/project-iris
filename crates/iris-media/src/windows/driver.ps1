# Signs the webcam driver in this folder, on the PC that will use it. Started by driver.rs with admin rights.
# Windows only installs drivers from publishers it trusts. The certificate made here is trusted by this PC alone, and its
# key is destroyed before the script ends, so nobody can ever sign anything else with it.
param([Parameter(Mandatory)][string]$Folder, [Parameter(Mandatory)][string]$Package, [Parameter(Mandatory)][string]$Subject)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$parts = "$Folder\package"
$list = "$Folder\$Package.cat"
$made = $null
try {
  $made = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=$Subject" -CertStoreLocation Cert:\LocalMachine\My `
    -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(20)
  $public = "$Folder\public.cer"
  [IO.File]::WriteAllBytes($public, $made.Export('Cert'))
  foreach ($store in 'Root', 'TrustedPublisher') { Import-Certificate -FilePath $public -CertStoreLocation "Cert:\LocalMachine\$store" | Out-Null }
  Remove-Item $public

  function Sign($file) {
    $r = Set-AuthenticodeSignature -FilePath $file -Certificate $made -HashAlgorithm SHA256
    if ($r.Status -ne 'Valid') { throw "$file could not be signed: $($r.Status), $($r.StatusMessage)" }
  }
  # The list holds a fingerprint of every file, so the files are finished first.
  Sign "$parts\$Package.dll"
  New-FileCatalog -Path $parts -CatalogFilePath $list -CatalogVersion 2.0 | Out-Null
  Sign $list
  Move-Item -Force $list "$parts\$Package.cat"
} finally {
  if ($made) { Remove-Item "Cert:\LocalMachine\My\$($made.Thumbprint)" -DeleteKey }
}
'signed'
