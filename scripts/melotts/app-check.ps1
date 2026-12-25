# Installs the built app and uses the local voice through the app's own interface.
# Meanwhile the separately started program from the manual keeps its port, as it would for someone who uses both.
param([Parameter(Mandatory)][string]$Package)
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
if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) { Set-DisplayResolution -Width 1920 -Height 1080 -Force }

# A folder with Chinese characters and a space, like a real user's.
$folder = Join-Path $env:RUNNER_TEMP ([string][char]0x5c0f + [char]0x660e + " voice")
Copy-Item $Package $folder -Recurse
$empty = (New-Item (Join-Path $env:RUNNER_TEMP "empty.txt") -Force).FullName
$manual = Start-Process "$folder\MeloTTS.exe" -PassThru -RedirectStandardInput $empty -RedirectStandardOutput "$out/manual.txt"

npm install --no-save --no-package-lock playwright-core
node scripts/melotts/app-check.mjs $app $out $folder $manual.Id
$code = $LASTEXITCODE
if ($manual.HasExited) { Write-Host "RESULT the separately started program was closed"; $code = 1 } else { Stop-Process -Id $manual.Id }
exit $code
