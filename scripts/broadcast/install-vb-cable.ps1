# Installs VB-CABLE without questions on a test machine. VB-CABLE is
# donationware by VB-Audio, https://vb-audio.com/Cable/. Needs administrator.
param([string]$Url = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip")
$ErrorActionPreference = "Stop"

$folder = Join-Path ([IO.Path]::GetTempPath()) "vb-cable"
New-Item -ItemType Directory -Force $folder | Out-Null
Invoke-WebRequest $Url -OutFile "$folder\cable.zip"
Write-Host "SHA-256 $((Get-FileHash "$folder\cable.zip").Hash)"
Expand-Archive "$folder\cable.zip" $folder -Force

$files = Get-ChildItem $folder -Include *.sys, *.cat, *Setup_x64.exe -Recurse
foreach ($file in $files) {
    $signature = Get-AuthenticodeSignature $file.FullName
    Write-Host "$($file.Name): $($signature.Status), $($signature.SignerCertificate.Subject), issued by $($signature.SignerCertificate.Issuer)"
}

# Trust the publisher up front; otherwise Windows asks in a dialog.
foreach ($catalog in $files | Where-Object Extension -eq ".cat") {
    $signature = Get-AuthenticodeSignature $catalog.FullName
    if ($signature.Status -ne "Valid") { throw "$($catalog.Name) is not signed properly" }
    $store = [Security.Cryptography.X509Certificates.X509Store]::new("TrustedPublisher", "LocalMachine")
    $store.Open("ReadWrite")
    $store.Add($signature.SignerCertificate)
    $store.Close()
}

Start-Service audiosrv
$setup = Start-Process "$folder\VBCABLE_Setup_x64.exe" -ArgumentList "-i", "-h" -PassThru
if (-not $setup.WaitForExit(120000)) { throw "The installer did not finish" }

foreach ($attempt in 1..30) {
    $endpoints = Get-PnpDevice -Class AudioEndpoint -Status OK -ErrorAction SilentlyContinue | Where-Object FriendlyName -like "*VB-Audio*"
    if ($endpoints.Count -ge 2) { $endpoints | Format-Table FriendlyName, Status; exit 0 }
    Start-Sleep 1
}
throw "The cable did not appear"
