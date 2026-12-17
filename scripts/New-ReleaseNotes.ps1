param([Parameter(Mandatory)][string]$KeyPath, [Parameter(Mandatory)][string]$Summary,
      [string]$Destination)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
if (!$Destination) { $Destination = Join-Path $root 'dist' }
$meta = cargo metadata --manifest-path "$root\Cargo.toml" --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
$version = ($meta.packages | Where-Object name -eq 'rift').version
$setup = Get-Item -LiteralPath "$Destination\Rift-Setup.exe"
if ($setup.VersionInfo.FileVersion.Trim() -ne "$version.0" -or $setup.Length -gt 64MB) {throw 'Setup version or size mismatch'}
if ($Summary -match '\p{Cc}') {throw 'Use a single line without control characters'}
$inputNotes = [IO.File]::ReadAllText("$root\docs\releases\v$version.md").TrimEnd()
if ($inputNotes -match '<!-- rift-v1 ') { throw 'Use unsigned release notes as input' }
$marker = & "$PSScriptRoot\Sign-Release.ps1" -KeyPath $KeyPath -Setup $setup.FullName -Version $version -Summary $Summary
$hash = (Get-FileHash -LiteralPath $setup.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
$body = @($inputNotes, '', "**Rift-Setup.exe · SHA-256**", '', ('`' + $hash + '`'), '', $marker, '') -join [Environment]::NewLine
[IO.File]::WriteAllText("$Destination\release.md", $body, [Text.UTF8Encoding]::new($false))
