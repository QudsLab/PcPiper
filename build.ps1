# Builds the program into .\output.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release --workspace
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
New-Item -ItemType Directory -Force output | Out-Null
Copy-Item target\release\whoisthere.exe output -Force
Get-ChildItem output | Select-Object Name, Length, LastWriteTime
