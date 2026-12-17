# PowerShell 7, Rust MSVC x64, Inno Setup 6
param([string]$Destination, [string]$Compiler, [switch]$SmokeTest)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
if (!$Compiler) {
    $Compiler = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
                 "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
                 (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source) |
        Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
}
if (!$Compiler) { throw 'Inno Setup 6 not found. Pass -Compiler with the path to ISCC.exe.' }
if (!$Destination) { $Destination = Join-Path $root 'dist' }
if ($SmokeTest) { $Destination = Join-Path $Destination 'smoke' }
$out = (New-Item -ItemType Directory -Path $Destination -Force).FullName
Push-Location $root
try {
    $meta = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'cargo metadata failed' }
    $version = ($meta.packages | Where-Object name -eq 'rift').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid version' }
    if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') { throw 'Use the Windows x64 MSVC toolchain' }
    cargo build --release --locked -j 4
    if ($LASTEXITCODE) { throw 'Build failed' }
    $bin = Join-Path $meta.target_directory 'release'
    $params = @("/DBinDir=$bin", "/DOutDir=$out", "/DAppVersion=$version")
    if ($SmokeTest) { $params += '/DSmokeTest=1' }
    & $Compiler @params "$root\installer\Rift.iss"
    if ($LASTEXITCODE) { throw 'Setup generation failed' }
    Get-FileHash -Algorithm SHA256 -LiteralPath "$out\Rift-Setup.exe"
} finally { Pop-Location }
