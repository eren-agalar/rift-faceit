# Rift sürümü yayımlama

Kullanıcıların indirdiği tek yayın dosyası `Rift-Setup.exe`. GitHub ayrıca [etiketin kaynak kod arşivlerini oluşturur](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). İmzalı bilgiler sürüm açıklamasındaki HTML yorumunda saklanır.

## Hazırlık

Windows x64, Rust MSVC, Windows SDK ve Visual Studio C++ Build Tools, PowerShell 7, Inno Setup 6 ve oturum açılmış GitHub CLI gerekir. Aşağıdaki komutlar depo kökünde çalışır. Örnekler sonraki sürüm içindir.

1. `Cargo.toml` sürümünü artır. `cargo check` ile kilit dosyasını yenile. Değişen bağımlılıkların lisanslarını `THIRD-PARTY-NOTICES.txt` dosyasında güncelle.
2. `docs/releases/v1.6.2.md` gibi yeni sürüme özel notları hazırla. Başlığı, indirme bağlantısını, sınırlamaları ve kullanıcıya yansıyan değişiklikleri kontrol et. SHA-256 ve imza sonradan eklenir.
3. Testleri çalıştır. QA derlemesinin gerçek profil yerine boş bir test dizini kullanmasını sağla. `qa` özelliğiyle oluşturulan uygulamayı dağıtma.

```powershell
# Node.js 20+
node --test tests/entry.test.cjs
cargo fmt --check
cargo clippy --all-targets --all-features --locked --release -- -D warnings
cargo test --locked --release
cargo test --locked --release store::tests::live_package -- --ignored
$env:RIFT_QA_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $env:RIFT_QA_DIR
cargo run --release --locked --features qa
Get-Content "$env:RIFT_QA_DIR\events.log"
# Panel, eklenti ve gezinme testleri için ayrı bir profil kullan.
$env:RIFT_QA_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $env:RIFT_QA_DIR
cargo run --release --locked --features qa -- --settings
Get-Content "$env:RIFT_QA_DIR\events.log"
Remove-Item Env:RIFT_QA_DIR
.\scripts\Build-Setup.ps1
```

Varsayılan çıktı `dist\Rift-Setup.exe`. `-SmokeTest` ile kısayol oluşturmayı, kaldırıcı kaydını ve çalıştırmayı atlayan bir deneme paketi `dist\smoke` altında üretilir. Dağıtım paketini ayrıca temiz bir Windows ortamında dene.

## Güncelleme imzası

`src/update-public-key.txt` yalnızca açık anahtardır. İmzalama için kullanılan özel anahtar depo dışında tutulur ve Windows DPAPI ile ilgili kullanıcı profiline bağlıdır. **Mevcut yayınlarda yeni anahtar oluşturma.** Windows profilini ve özel anahtarı koru. Sadece şifreli dosyanın kopyası başka bir profilde yeterli olmayabilir. Anahtar kaybolursa kurulu istemciler yeni anahtarla imzalanmış sürümleri kabul etmez.

`RIFT_SIGNING_KEY` bu PowerShell oturumunda var olan özel anahtar dosyasının tam yolunu göstermelidir. Anahtar içeriğini ortam değişkenine koyma. Özet tek satır ve en fazla 600 karakter olmalıdır.

```powershell
.\scripts\New-ReleaseNotes.ps1 -KeyPath $env:RIFT_SIGNING_KEY -Summary 'Bu sürümdeki değişikliklerin kısa özeti.'
Get-Content .\dist\release.md
```

İmza ECDSA P-256 ve SHA-256 kullanır. Sürüm etiketi, dosya özeti, bayt sayısı ve ekranda gösterilen UTF-8 özet birlikte imzalanır. Kurulumdan hemen önce dosya tekrar doğrulanır. Bu mekanizma Windows Authenticode imzasından bağımsızdır.

## GitHub

Değişiklikleri gözden geçir, kaynak kodu ve notları commit et. Derlemenin bu commit ile eşleştiğini kontrol et. Aşağıdaki etiketi yeni sürüme göre değiştir. Mevcut bir etiketi veya yayımlanan paketi değiştirme.

```powershell
$tag = 'v1.6.2'
git push origin main
git tag -a $tag -m "Rift $tag"
git push origin $tag
gh release create $tag .\dist\Rift-Setup.exe --repo eren-agalar/rift-faceit --verify-tag --title "Rift $tag" --notes-file .\dist\release.md --latest
cargo test --release --locked update::tests::published_setup -- --ignored
```

Son test en yeni kararlı paketi GitHub’dan alır, bilgileri ve dosyayı doğrular. Kurulumu çalıştırmaz. Yayın açıklamasını düzenlerken `<!-- rift-v1 … -->` satırını koru. Paketi yeniden derlersen yayımlamadan önce tekrar imzala.

Bağımsız bir çatallama yayımlıyorsan GitHub hedefini, kurulum kimliğini, veri klasörünü ve doğrulama anahtarını kendi projen için değiştir. Kendi kopyanda yeni bir açık anahtar için `Sign-Release.ps1 -Initialize` kullanılabilir. Mevcut anahtarı olan bir istemciye bu yolla güncelleme gönderilemez.
