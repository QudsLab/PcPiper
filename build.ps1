# Builds the program into .\output. With -Release also the installer, the portable zip and their SHA-256.
param([switch]$Release)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
# Paths of this computer have no place in a program for others.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$HOME=home", "--remap-path-prefix=$PSScriptRoot=pcpiper") -join [char]0x1f
cargo build --release --locked -p pcpiper-native
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$env:CARGO_ENCODED_RUSTFLAGS = $null
New-Item -ItemType Directory -Force output | Out-Null
Copy-Item target\release\pcpiper-native.exe output\PcPiper.exe -Force
if ($Release) {
    $version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+)"').Groups[1].Value
    $to = "output\release-$version"
    New-Item -ItemType Directory -Force $to | Out-Null
    # The same file: with "setup" in its name it offers to install itself.
    Copy-Item output\PcPiper.exe "$to\PcPiper-$version-setup.exe" -Force
    Compress-Archive output\PcPiper.exe, LICENSE, THIRD-PARTY.md, licenses "$to\PcPiper-$version-portable.zip" -Force
    Get-ChildItem $to -Exclude SHA256SUMS.txt | ForEach-Object { "$((Get-FileHash $_).Hash.ToLower())  $($_.Name)" } | Set-Content "$to\SHA256SUMS.txt"
    Get-Content "$to\SHA256SUMS.txt"
}
Get-ChildItem output -File | Select-Object Name, Length, LastWriteTime
