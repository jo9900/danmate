# Installs the built app, uses it through its own interface, and looks at what a server received.
param([int]$minutes = 10)
$ErrorActionPreference = "Stop"
$out = "artifacts"
New-Item $out -ItemType Directory -Force | Out-Null
$setup = (Get-ChildItem installer/*.exe).FullName
Start-Process $setup "/S" -Wait
$app = "$env:LOCALAPPDATA\Danmate\danmate.exe"
if (-not (Test-Path $app)) { throw "the installer did not install $app" }
npm install --no-save --no-package-lock playwright-core
./scripts/broadcast/open-page.ps1
Start-Sleep 6
node scripts/broadcast/app-check.mjs $app $out $minutes
$code = $LASTEXITCODE
foreach ($file in Get-ChildItem "$out/*.flv") {
  ffmpeg -v error -y -ss 4 -i $file -frames:v 1 "$out/$($file.BaseName).png"
  Write-Host "RESULT received $($file.BaseName) $(python scripts/broadcast/analyse.py $file)"
}
Remove-Item "$out/*.flv"
exit $code
