# PowerShell 7 on Windows. Only the public verification key belongs in source control.
param([Parameter(Mandatory)][string]$KeyPath,[switch]$Initialize,
      [string]$Setup,[string]$Version,[string]$Summary)
$ErrorActionPreference='Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$pub = Join-Path $root 'src\update-public-key.txt'
$full = [IO.Path]::GetFullPath($KeyPath)
if($full.StartsWith(($root+'\'),[StringComparison]::OrdinalIgnoreCase)){throw 'Keep the signing key outside the checkout.'}
$signer=[Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
$scope=[Security.Cryptography.DataProtectionScope]::CurrentUser
try {
 if($Initialize) {
   if((Test-Path $full) -or (Test-Path $pub)){throw 'Key already exists. Never replace it during an update.'}
   $raw=$signer.ExportPkcs8PrivateKey()
   $protected=[Security.Cryptography.ProtectedData]::Protect($raw,$null,$scope)
   [IO.File]::WriteAllBytes($full,$protected)
 } else {
   $raw=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($full),$null,$scope)
   $n=0
   $signer.ImportPkcs8PrivateKey($raw,[ref]$n)
 }
 $pt=$signer.ExportParameters($false).Q
 $encoded=[Convert]::ToBase64String([byte[]](@(4)+$pt.X+$pt.Y))
 if($Initialize){[IO.File]::WriteAllText($pub,$encoded);return}
 if($encoded -cne [IO.File]::ReadAllText($pub).Trim()){throw 'Signing key mismatch'}
 if($Version -cnotmatch '^\d+\.\d+\.\d+$' -or !$Summary -or $Summary.Length -gt 600){throw 'Check version and summary'}
 $info=Get-Item -LiteralPath $Setup
 if($info.Name -cne 'Rift-Setup.exe'){throw 'Incorrect filename'}
 $hash=(Get-FileHash $info.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
 $data=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($Summary))
 $message="rift-v1 v$Version $hash $($info.Length) $data"
 $sig=$signer.SignData([Text.Encoding]::UTF8.GetBytes($message),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)
 "<!-- $message $([Convert]::ToBase64String($sig)) -->"
} finally {
 if($raw){[Array]::Clear($raw,0,$raw.Length)}
 $signer.Dispose()
}