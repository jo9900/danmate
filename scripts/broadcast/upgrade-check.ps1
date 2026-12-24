# Installs the last version with the former name, then the new one over it while the old one is running.
$ErrorActionPreference = "Stop"
New-Item artifacts -ItemType Directory -Force | Out-Null
$policy = "HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
New-Item $policy -Force | Out-Null
foreach ($name in "danmate.exe", "streamerpal.exe") { Set-ItemProperty $policy -Name $name -Value "--remote-debugging-port=9222" }
npm install --no-save --no-package-lock playwright-core

Invoke-WebRequest "https://github.com/jo9900/danmate/releases/download/v0.1.7/Danmate_0.1.7_x64-setup.exe" -OutFile former.exe
Start-Process ./former.exe "/S" -Wait
$former = "$env:LOCALAPPDATA\Danmate"
Start-Process "$former\danmate.exe"
node scripts/broadcast/upgrade-check.mjs write
if ($LASTEXITCODE) { throw "the former version could not be set up" }

Start-Process (Get-ChildItem installer/*.exe).FullName "/S" -Wait
$links = @("$env:APPDATA\Microsoft\Windows\Start Menu\Programs", [Environment]::GetFolderPath("Desktop")) | ForEach-Object { Get-ChildItem $_ -Recurse -Filter *.lnk } | ForEach-Object Name
$listed = Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall | ForEach-Object PSChildName
Write-Host "RESULT shortcuts $($links -join ', ')"
Write-Host "RESULT installed programs $($listed -join ', ')"
if (Get-Process danmate -ErrorAction SilentlyContinue) { throw "the former version is still running" }
if (Test-Path $former) { throw "files of the former version are left: $(Get-ChildItem $former -Recurse)" }
if ($listed -contains "Danmate" -or $listed -notcontains "StreamerPal") { throw "the list of installed programs is wrong" }
if ($links -contains "Danmate.lnk" -or $links -notcontains "StreamerPal.lnk") { throw "the shortcuts are wrong" }

Start-Process "$env:LOCALAPPDATA\StreamerPal\streamerpal.exe"
node scripts/broadcast/upgrade-check.mjs read
exit $LASTEXITCODE
