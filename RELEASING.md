# Publishing Rift

The only uploaded release asset is `Rift-Setup.exe`. GitHub also provides [source archives for the tag](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). The updater reads a signed HTML comment in the release notes.

## Prepare and test

Use Windows x64, Rust MSVC, the Windows SDK and Visual Studio C++ Build Tools, PowerShell 7, Node.js 20+, Inno Setup 6 with all six language files, and an authenticated GitHub CLI. Run commands from the repository root.

1. Bump the version in `Cargo.toml` and run `cargo check` to update the lockfile. Refresh `THIRD-PARTY-NOTICES.txt` for dependency changes.
2. Write English notes in `docs/releases/vX.Y.Z.md`. Check versioned links. The signing script appends the digest and signature.
3. Keep the English, Turkish, German, French, Spanish and Russian dictionaries in `src/locales` aligned. Check the panel at the minimum window size and test a fresh install and an upgrade.
4. Run the checks below with fresh test directories. The live package and QA tests require a network connection. Review the event logs. Never distribute a QA build or upload profile folders.

```powershell
node --test tests/entry.test.cjs
cargo fmt --check
cargo clippy --all-targets --all-features --locked --release -- -D warnings
cargo test --locked --release
cargo test --locked --release store::tests::live_package -- --ignored

function New-RiftTestProfile {
    $env:RIFT_QA_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $env:RIFT_QA_DIR
}
New-RiftTestProfile
cargo run --release --locked --features qa
Get-Content "$env:RIFT_QA_DIR\events.log"
New-RiftTestProfile
cargo run --release --locked --features qa -- --settings
Get-Content "$env:RIFT_QA_DIR\events.log"

$env:RIFT_LOCALE_QA = '1'
foreach ($lang in 'en','tr','de','fr','es','ru') {
    New-RiftTestProfile
    Set-Content "$env:RIFT_QA_DIR\rift-language.txt" $lang
    cargo run --release --locked --features qa -- --settings
    Get-Content "$env:RIFT_QA_DIR\events.log"
}
Remove-Item Env:RIFT_LOCALE_QA, Env:RIFT_QA_DIR
.\scripts\Build-Setup.ps1
```

The default output is `dist\Rift-Setup.exe`. Use `-SmokeTest` for an isolated package in `dist\smoke` without shortcuts, uninstaller registration or app launch. Test the production installer in a clean Windows environment as well.

## Sign the update

Only the public key belongs in `src/update-public-key.txt`. Keep the private key outside the checkout. Windows DPAPI protects it using the signing user's profile. Preserve both the key and the Windows profile. Copying the encrypted file alone may be insufficient for recovery. Existing clients reject releases signed with a different key.

Set `RIFT_SIGNING_KEY` to the absolute path of the encrypted key file in this PowerShell session. Use a single English summary of at most 600 characters.

```powershell
.\scripts\New-ReleaseNotes.ps1 -KeyPath $env:RIFT_SIGNING_KEY -Summary 'A short summary for the update prompt.'
Get-Content .\dist\release.md
```

The ECDSA P-256 signature covers the tag, SHA-256 digest, byte count and encoded UTF-8 summary. Rift verifies the installer again before launching it. This mechanism is separate from Windows Authenticode.

## Publish

Review and commit the changes. Confirm the build matches that commit. Replace the example tag with the release version. Keep published tags and binaries intact.

```powershell
$tag = 'v1.7.1'
git push origin main
git tag -a $tag -m "Rift $tag"
git push origin $tag
gh release create $tag .\dist\Rift-Setup.exe --repo eren-agalar/rift-faceit --verify-tag --title "Rift $tag" --notes-file .\dist\release.md --latest
cargo test --release --locked update::tests::published_setup -- --ignored
```

The final test downloads and verifies the latest stable package without running it. Preserve the `<!-- rift-v1 … -->` line when editing release notes. Sign again if the installer or signed summary changes before publication.

For an independent fork, change the update repository, app ID, data directory and public key. Use `Sign-Release.ps1 -Initialize` only for a new signing identity in your own fork.
