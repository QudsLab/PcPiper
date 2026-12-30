# Signs the Windows files in .\output, checks each signature and writes the new SHA-256. `-Must`: without a certificate this
# is a mistake; a release is made that way. The certificate is the one that Windows knows for signing programs: from a card,
# a stick, or a service such as SimplySign while it is connected. With several, PCPIPER_SIGN says which, by its thumbprint.
param([string[]]$Files = @(), [string]$Pfx = '', [string]$Password = '', [switch]$Must)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
if (-not $Files) { $Files = Get-ChildItem output\PcPiper-win-*.exe | ForEach-Object FullName }
if (-not $Files) { throw 'There is nothing to sign in .\output' }
if ($Pfx) { $with = @('/f', $Pfx); if ($Password) { $with += '/p', $Password } }
else {
    $all = @(Get-ChildItem Cert:\CurrentUser\My, Cert:\LocalMachine\My -CodeSigningCert | Where-Object { $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date) -and $_.Verify() } | Sort-Object Thumbprint -Unique)
    if ($env:PCPIPER_SIGN) { $all = @($all | Where-Object Thumbprint -eq ($env:PCPIPER_SIGN -replace '\s')) }
    if ($all.Count -gt 1) { throw "There are $($all.Count) certificates. Set PCPIPER_SIGN to the thumbprint of one: $(($all | ForEach-Object { "$($_.Thumbprint) $($_.Subject)" }) -join '; ')" }
    if (-not $all) { if ($Must -or $env:PCPIPER_SIGN) { throw 'No certificate for signing programs was found, so nothing was signed.' }; Write-Host 'Not signed: there is no certificate for signing programs on this computer.'; return }
    $with = @('/sha1', $all[0].Thumbprint); if ($all[0].PSParentPath -like '*LocalMachine*') { $with += '/sm' }
}
$chip = if ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' }
$tool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\$chip\signtool.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $tool) { throw 'signtool is missing. It is part of the Windows SDK.' }
foreach ($file in $Files) {
    # With a stamp of the time the signature stays good after the certificate has ended. The services are sometimes away.
    $done = $false
    foreach ($clock in 'http://time.certum.pl', 'http://timestamp.digicert.com') {
        & $tool.FullName sign /q /fd sha256 /tr $clock /td sha256 /d PcPiper /du https://github.com/QudsLab/PcPiper @with $file
        if ($LASTEXITCODE -eq 0) { $done = $true; break }
    }
    if (-not $done) { throw "$file could not be signed" }
    $s = Get-AuthenticodeSignature $file
    if (-not $s.TimeStamperCertificate) { throw "$file has no stamp of the time" }
    # A certificate from a file is only for trying this out: nobody trusts it.
    if ($s.Status -ne 'Valid' -and -not $Pfx) { throw "$file is signed, but Windows says: $($s.StatusMessage)" }
    Write-Host "Signed: $(Split-Path $file -Leaf), by $($s.SignerCertificate.GetNameInfo('SimpleName', $false))"
}
# The files are others now, so their sums are too. Those of the other systems stay.
$list = 'output\SHA256SUMS.txt'; $mine = $Files | ForEach-Object { Split-Path $_ -Leaf }
$rest = if (Test-Path $list) { Get-Content $list | Where-Object { $_ -and ($_ -split '\s+', 2)[1] -notin $mine } }
@($rest) + @($Files | ForEach-Object { "$((Get-FileHash $_).Hash.ToLower())  $(Split-Path $_ -Leaf)" }) | Where-Object { $_ } | Set-Content $list
