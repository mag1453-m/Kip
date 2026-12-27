# Kip

[English](docs/README.en.md) · [Windows x64 indir](https://github.com/mag1453-m/Kip/releases/latest/download/Kip.exe) · [Sürümler](https://github.com/mag1453-m/Kip/releases) · [Hata bildir](https://github.com/mag1453-m/Kip/issues)

Kip, Spotify’ı oyun veya uygulama değiştirmeden kontrol etmek için Rust ile yazılmış bir Windows mini oynatıcısıdır. Müziği Spotify çalar. Kip, Windows’un medya denetimlerini kullanır.

![Kip Dinamik Ada ayarları](docs/island-tr.png)

## Kurulum

1. Windows 10 veya 11 x64 bilgisayarında [Kip.exe](https://github.com/mag1453-m/Kip/releases/latest/download/Kip.exe) dosyasını aç.
2. İlk kurulumda oynatıcı görünümünü ve başlatma tercihlerini seç.
3. Spotify’da bir şarkı aç. Dinamik Ada’yı genişletmek için imleci üzerine getir.

Penceredeki × düğmesi Kip’i sistem tepsisine gönderir. Saatin yanındaki Kip simgesine sol tıklayarak oynatıcıyı geri getir. Ayarlar ve çıkış için sağ tıkla.

Kaldırmak için Windows Ayarlar › Uygulamalar › Yüklü uygulamalar bölümünde Kip’i bul ve Kaldır’ı seç. Ayarlarını saklayabilir veya silebilirsin.

## Özellikler

| Bölüm | Denetimler |
| --- | --- |
| Dinamik Ada | Şarkı değişiminde genişleme, canlı ses dalgası ve tek satır söz |
| Oynatıcı | Albüm kapağı, renkler, boyut, opaklık, monitör ve konum |
| Ses ve sözler | Discord sesi geldiğinde müziği kısma, tekerlekle ses ayarı ve zamanlı sözlere tıklayarak sarma |
| Oyun | Tıklamaları geçirme, performans ve yayıncı modları, CS2 skor yerleşimi ve oyun profilleri |
| Kısayollar | Oynatma, önceki ve sonraki parça, ses kontrolü |
| Sistem | Türkçe ve İngilizce, başlangıç tercihleri, Spotify Web algılama |
| Güncellemeler | Otomatik veya elle sürüm kontrolü |

<details>
<summary>Oyun ayarlarını göster</summary>

![Kip oyun ayarları](docs/gaming-tr.png)

</details>

## Veri ve bağlantılar

- Spotify Web için [web oynatıcıda](https://open.spotify.com/) bir parça başlat. Kip pencere başlığı, erişilebilirlik bilgileri ve Windows medya oturumunu yerel olarak eşleştirir. Destek tarayıcıya göre değişir. Web modunda sesi tarayıcıdan ayarla.
- Sözleri açtığında Kip, şarkı adı ve sanatçıyla [LRCLIB](https://lrclib.net/) üzerinde arama yapar. Sözler açıkken yeni parça için de arama yapılır. Zaman bilgisi bulunan sözlere tıklayarak ilgili bölüme git.
- Ayarlar ve oyun profilleri `%LOCALAPPDATA%\Kip` altında saklanır. Yayıncı modunda yayından önce kayıt önizlemesini kontrol et.
- Otomatik güncellemeler açıksa Kip başlangıçta ve altı saatte bir bu deponun GitHub Releases bölümünü kontrol eder. İmzalı sürüm bilgisini ve EXE’nin SHA-256 özetini doğrular. Yeni sürüm sonraki açılışta kurulur.

## Kaynaktan derleme

Windows x64, Rustup ve GNU hedefi için MinGW-w64 araçları gerekir. Test edilen Rust sürümü 1.100.1.

```powershell
git clone https://github.com/mag1453-m/Kip.git
Set-Location Kip
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --locked --release
cargo +stable-x86_64-pc-windows-gnu test --locked --release -- --test-threads=1
```

Çıktı `target\release\Kip.exe` konumundadır. [Geliştirme ve imzalama rehberi](docs/DEVELOPMENT.md) testleri ve güncelleme anahtarlarını açıklar.

## Lisans

Kip kaynak kodu [GNU GPL v3.0 veya sonrası](LICENSE) kapsamındadır. Yazı tipleri [SIL OFL 1.1](src/OFL.txt) kapsamındadır. [Üçüncü taraf bildirimleri](THIRD-PARTY-NOTICES.txt) ayrıca sunulmuştur.

Kip bağımsız bir projedir. Spotify ile resmî bağlantısı yoktur.
