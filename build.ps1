# Builds the installer and its SHA-256 into .\output. There is no other version: the installer also updates.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
# Paths of this computer have no place in a program for others.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$HOME=home", "--remap-path-prefix=$PSScriptRoot=pcpiper") -join [char]0x1f
cargo build --release --locked -p pcpiper-native
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$env:CARGO_ENCODED_RUSTFLAGS = $null
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+)"').Groups[1].Value
New-Item -ItemType Directory -Force output | Out-Null
$chip = if ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' }
$setup = "output\PcPiper-win-$version-$chip.exe"
Copy-Item target\release\pcpiper-native.exe $setup -Force
"$((Get-FileHash $setup).Hash.ToLower())  $(Split-Path $setup -Leaf)" | Set-Content output\SHA256SUMS.txt
& tools\sign.ps1
Get-Content output\SHA256SUMS.txt
