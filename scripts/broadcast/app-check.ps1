# Installs the built app, uses it through its own interface, and looks at what a server received.
param([int]$minutes = 10)
$ErrorActionPreference = "Stop"
$out = "artifacts"
New-Item $out -ItemType Directory -Force | Out-Null
$setup = (Get-ChildItem installer/*.exe).FullName
Start-Process $setup "/S" -Wait
$app = "$env:LOCALAPPDATA\StreamerPal\streamerpal.exe"
if (-not (Test-Path $app)) { throw "the installer did not install $app" }
# Lets the check reach the page inside the app. The matching environment variable is ignored for administrators.
$policy = "HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
New-Item $policy -Force | Out-Null
Set-ItemProperty $policy -Name "streamerpal.exe" -Value "--remote-debugging-port=9222"
# The first size of the app window does not fit the screen of the test machine.
if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) { Set-DisplayResolution -Width 1920 -Height 1080 -Force }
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
