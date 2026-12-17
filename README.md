<p align="center"><img src="assets/rift.png" width="88" alt="Rift"></p>
<h1 align="center">Rift</h1>
<p align="center"><strong>FACEIT’te Chrome eklentilerini kullan, CS2’ye daha fazla RAM bırak.</strong><br>Windows x64 · Rust · WebView2 · MIT</p>
<p align="center"><a href="https://github.com/eren-agalar/rift-faceit/releases/latest/download/Rift-Setup.exe"><strong>⬇ Rift-Setup.exe indir</strong></a>　·　<a href="https://github.com/eren-agalar/rift-faceit/releases/latest">Sürüm notları</a>　·　<a href="#olcum">RAM ölçümleri</a>　·　<a href="https://github.com/eren-agalar/rift-faceit/issues">Sorun bildir</a></p>

## Rift’i neden yaptık? 😄

Kullandığımız FACEIT masaüstü uygulamasına istediğimiz Chrome eklentilerini kuramıyorduk. Üstelik uygulama bizim bilgisayarımızda fazla RAM tüketiyordu. Eklentiler için FACEIT’i tarayıcıda açtık. Bu kez de tarayıcı, özellikle CS2 açıkken, oyuna bırakmak istediğimiz belleği kullanıyordu.

**Rift’i tam da bu iki sorunu birlikte çözmek için yaptık. Asıl hedefimiz, FACEIT’te sevdiğimiz Chrome eklentilerini kullanırken RAM tüketimini düşük tutmak.** Kendi bilgisayarında sonucu görebilmen için CS2 açıkken Rift’in RAM kullanımını ölçen bir rapor ekledik.

> **Ölçümler konusunda açık olalım.** Resmî istemci, tarayıcı ve Rift’i aynı koşullarda karşılaştırmadık. Her sistemde daha az bellek kullanacağına, belirli bir MB değerine veya FPS artışına söz veremeyiz. Aşağıda kendi testlerimizde RAM’in arttığı sonuçları da paylaşıyoruz.

![Rift paneli, FACEIT’i açma düğmesi ve uygulama içindeki Chrome Web Mağazası araması](docs/images/Rift-Onizleme.png)

## 🚀 İlk kurulum

1. Windows 10 veya 11 x64 üzerinde [Rift-Setup.exe](https://github.com/eren-agalar/rift-faceit/releases/latest/download/Rift-Setup.exe) dosyasını indir. İlk kurulumda açık olan eski Rift kopyalarını kapat. Kurulum konumunu seç.
2. Başlat menüsünden **Rift**’i aç. İlk kullanımda doğrudan FACEIT’in **Oturum aç** ekranı gelir. Giriş yapmadan önce üst çubukta `accounts.faceit.com` yazdığını kontrol et. FACEIT güvenlik doğrulaması veya çerez tercihi gösterebilir. Oturumun açıksa FACEIT ana sayfası açılır.
3. Sağ üstteki **Eklentiler** düğmesiyle Rift paneline geç. **Chrome Web Mağazası** bölümünde bir eklenti ara. Mağaza sayfasında üst çubuktan **Rift’e kur** seçeneğini kullan. Mağaza bağlantısını veya eklenti kimliğini de girebilirsin.
4. Eklenti adını, erişeceği siteleri ve izinleri incele. Yalnızca güvendiğin eklentileri onayla. Panelden devre dışı bırakabilir veya kaldırabilirsin.

**Başlangıç ekranını değiştirmek istersen** panelin altındaki **Başlangıç ekranı** menüsünden **Rift paneli** veya **FACEIT** seç. 1.6.1 mevcut seçimini korur. Panelden **FACEIT’i aç** düğmesi de aynı giriş adımlarını izler. **FACEIT’e dön** açık sayfanı korur.

Rift, açılışta FACEIT’in Türkçe ana sayfasını yükler. Ziyaretçiler için görünen **Giriş yap** düğmesini bir kez kullanır. Oturum açma işlemini FACEIT yönetir. Bu yönlendirme kodu parola, çerez veya oturum anahtarlarını okumaz. Site tasarımı değişirse ya da sayfa geç yüklenirse **Giriş yap** düğmesine kendin basman gerekebilir.

Rift, FACEIT sitesini uygulama içinde [Microsoft WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) ile gösterir. Ayrı bir Edge penceresi açman gerekmez. Görev Yöneticisi’nde `msedgewebview2.exe` süreçleri görmen normal. Çalışma zamanı eksikse Microsoft’un **Evergreen Runtime x64** paketini kur. Rift’in kurulum dosyası bu bileşeni içermez.

**İlk indirme için güvenlik bilgisi** — Windows kurulum dosyasında Authenticode imzası yok. Windows tanınmayan yayıncı uyarısı gösterebilir. İndirme adresini ve [sürüm notlarındaki](https://github.com/eren-agalar/rift-faceit/releases/latest) SHA-256 değerini kontrol et. Aşağıdaki [PowerShell komutunu](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.utility/get-filehash) indirme klasöründe çalıştır. Değerler uyuşmuyorsa dosyayı çalıştırma.

```powershell
Get-FileHash .\Rift-Setup.exe -Algorithm SHA256
```

## 🧩 Eklentiler ve oyun modu

| Ne yapmak istiyorsun? | Rift’te nasıl çalışıyor? |
| --- | --- |
| Eklenti kullanmak | Rift, mağazadan alınan CRX3 paketinin imzalarını ve kimliğini kontrol eder. Uyumlu Manifest V3 eklentilerini FACEIT profiline ekler. |
| Hangi eklentinin yük oluşturduğunu görmek | **Performansı ölç** yaklaşık üç saniye arayla iki örnek alır. Yalnızca tek bir eklentiyle eşleştirilebilen işlemlere CPU ve RAM değeri yazar. Çizgi varsa ayrı ölçüm alınamamıştır. Sayfayla ortak çalışan betiklerin yükü bu satırda görünmeyebilir. |
| CS2’ye geçmek | Rift `cs2.exe` çalıştığını algıladığında düşük bellek moduna geçer. Belirli sessiz videoları ve ana sayfadaki döngüsel tanıtım animasyonunu duraklatabilir. Pencereyi küçültmek de düşük bellek modunu etkinleştirir. |
| Bellek kullanımını takip etmek | **CS2 RAM raporu** son oturumdaki örnekleri, ortalamayı ve en yüksek değeri gösterir. Rift kendi işlemini ve WebView2 alt süreçlerini sayar. CS2’nin belleği bu toplama girmez. |

**Uyumluluk sınırları** — WebView2’de tüm Chrome API’leri, araç çubuğu işlevleri ve oturum açma yöntemleri çalışmayabilir. Eklentiler RAM tüketimini artırabilir ve izinleri kapsamında sayfa içeriğini okuyabilir veya değiştirebilir. İmza kontrolü eklentinin davranışına güvence vermez. Rift’in güncelleyicisi eklentileri güncellemez. Sayfada bir sorun yaşarsan eklentileri devre dışı bırak. **Ayarlar ve yardım → Reklam ve ölçüm betiklerini sınırla** seçeneğini kapatıp sayfayı yenilemeyi de dene.

<details>
<summary><strong>İzin ekranını ve eklenti ölçümünü gör</strong></summary>

![Kurulumu onaylamadan önce eklentinin istediği izinler](docs/images/Rift-Izinler.png)
![Eklentinin ölçülebilen CPU ve RAM kullanımı](docs/images/Rift-Eklenti-Performansi.png)

</details>

<a id="olcum"></a>
## 📊 RAM gerçekten ne kadar düşüyor?

Kısa süreli en düşük değer yanıltıcı olabilir. Sayfa yüklenirken, bir eklenti çalışırken veya pencereyi yeniden açtığında bellek kullanımı artabilir. **CS2 RAM raporu** içindeki **özel fiziksel RAM** satırına ve yeterince uzun bir oturumda ilk dakika hariç ortalamaya bak. Ayrılmış bellek ve çalışma kümesi farklı ölçümlerdir. Bu satırları birbirine ekleme.

Aşağıdaki sonuçlar bir bilgisayardaki **eski Rift 1.4 ve 1.5** denemelerinden. 1.6 serisi için doğrudan karşılaştırma yapmadık.

| Ölçüm | Rift 1.4 | Rift 1.5 |
| --- | ---: | ---: |
| İlk ölçüm aralığında ortalama özel fiziksel RAM | 184,1 MiB | 203,1 MiB |
| Yaklaşık 40. saniyedeki özel fiziksel RAM | 81,1 MiB | 76,1 MiB |
| Toplam işlemci kapasitesindeki ortalama pay | %0,919 | %0,129 |
| FACEIT ilk yükleme süresi, ortanca | 626 ms | 570,5 ms |
| FACEIT içinde CS2 bölümüne geçiş, ortanca | 654 ms | 644,5 ms |

**Başlangıçta ortalama RAM 19 MiB arttı.** Daha sonraki örneklerde yaklaşık 5 MiB düşüş gördük. İki anlık sonucu tüm maç boyunca beklememek gerek. Geçişteki 9,5 ms fark da ölçüm hassasiyetinin altında kaldı.

<details>
<summary>Bu sayıları nasıl ölçtük? Kendi bilgisayarımda nasıl karşılaştırırım?</summary>

CS2 açıkken her sürüm için iki kez yaklaşık 28 saniye boyunca iki saniyede bir örnek aldık. Sekiz mantıksal işlemcili Windows x64 bilgisayarda Türkçe ana sayfa arka plandaydı. Yeni, oturum açılmamış, eklentisiz profiller kullandık. Gerçek maçtaki FPS’yi ölçmedik.

Yükleme ve geçiş için sürümleri sırayla altışar kez başlattık. İlk yüklemeyi uygulamanın başlangıcından WebView2 yükleme olayına kadar ölçtük. Tıklama sonrası hedef içeriği yaklaşık 30 ms aralıklarla aradık. 1.5’te en uzun CS2 bölümüne geçiş 1,83 saniyeydi.

Kendi karşılaştırman için aynı sayfada ve aynı pencere durumunda birkaç dakikalık iki oturum dene. İlkinde eklentileri kapat, ikincisinde yalnızca ölçmek istediğin eklentiyi aç. İkinci denemeden önce ilk raporu kaydet. Aynı koşulları tekrarla ve ortalamaları karşılaştır.

</details>

## 🔄 Uygulama içinden güncelleme

1.6.0 ile birlikte Rift, açıkken yaklaşık 12 saniye sonra ve ardından altı saatte bir GitHub’daki en son kararlı sürümü denetler. CS2 açıkken otomatik denetimi erteler. Yeni sürüm varsa imzalı sürüm bilgilerini denetler, kurulumu arka planda indirir ve boyutuyla SHA-256 özetini doğrular.

**Daha sonra** ile erteleyebilirsin. **Kapat ve güncelle** seçeneği onayınla Rift’i kapatır, kurulumu başlatır ve başarılı kurulumdan sonra Rift’i yeniden açar. CS2 açıkken kurulum engellenir. Otomatik indirmeyi **Ayarlar ve yardım → GitHub’dan otomatik indir** bölümünden kapatabilir, **Güncellemeleri denetle** ile elle kontrol edebilirsin. 1.5 ve daha eski kopyalardan ilk geçiş için kurulum dosyasını bir kez çalıştır.

<details>
<summary>Örnek güncelleme ekranını gör</summary>

Görsel, güncelleme iletişim kutusunun test sırasında alınmış bir örneğidir. [Yayımlanmış sürümleri buradan görebilirsin.](https://github.com/eren-agalar/rift-faceit/releases)

![Güncellemenin özeti, erteleme ve kullanıcı onayı](docs/images/Rift-Guncelleme.png)

</details>

## 🔐 Veriler ve bağımsızlık

- **Yerel veriler** — Kurulumun varsayılan konumu `%LOCALAPPDATA%\Programs\Rift`. [WebView2 profilinde](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder) oturum çerezleri ve önbellek bulunabilir. Profiller, eklentiler, ayarlar, güncelleme dosyaları ve `Rift-CS2-RAM.md` varsayılan olarak `%LOCALAPPDATA%\Rift` altında tutulur. Özel konum için `RIFT_DATA_DIR` ortam değişkenine tam klasör yolu ver. Kaldırıcı bu verileri korur. Profil klasörünü başkalarıyla paylaşma.
- **Ağ bağlantıları** — FACEIT ve sayfanın yüklediği hizmetler, mağaza için Google, güncellemeler için GitHub ile bağlantı kurulur. Rift, RAM raporunu geliştiriciye göndermez. WebView2, siteler ve kurduğun eklentiler kendi veri politikalarına tabidir.
- **Bağımsız proje** — Rift, FACEIT veya Valve tarafından geliştirilmedi veya onaylanmadı. FACEIT Anti-Cheat’in yerini almaz. Oyun modunu açmak için Windows işlem listesini kontrol eder. Oyun dosyalarını değiştirmez. Platform kurallarını ve kullandığın eklentileri kendin değerlendir. Hesap güvenliği veya yaptırım konusunda garanti veremeyiz.
- **Sorun bildirirken** — [Issues](https://github.com/eren-agalar/rift-faceit/issues) üzerinden Rift sürümünü, Windows ve WebView2 sürümünü, sorunu tekrarlama adımlarını paylaş. Çerezleri, erişim anahtarlarını ve kişisel bilgileri çıkar.

## 🛠 Kaynak kod ve lisans

Windows x64 üzerinde Rust MSVC araç zinciri, Visual Studio C++ Build Tools ve Windows SDK ile derleyebilirsin. Setup üretmek için ayrıca Inno Setup 6 ve PowerShell 7 gerekir.

```powershell
cargo test --locked
cargo build --release --locked
.\scripts\Build-Setup.ps1
```

[MIT lisansı](LICENSE) · [Bağımlılıkların lisansları](THIRD-PARTY-NOTICES.txt) · [Paketleme ve güncelleme imzası](RELEASING.md) · [Güncelleyici kaynak kodu](src/update.rs)

MIT lisansı Rift’in kendi kodunu kapsar. FACEIT, CS2 ve Chrome adları ilgili sahiplerine aittir.
