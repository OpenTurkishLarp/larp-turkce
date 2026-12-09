# GTA VI — larp Türkçe paketi

[larp (LarpCity)](https://github.com/larpcity/larp) (GTA VI'nin Xbox Series sürümünü Windows'ta çalıştıran açık kaynak proje) için Türkçe paket. Bu depo larp'ın bir çatalıdır; larp'ın kodu ve bizim değişikliklerimiz aynı lisansla (GPL-3.0) burada.

**Oyun dosyası içermez ve oyun dosyasına bağlantı vermez.** Kendi yasal GTA VI (Xbox Series, sürüm 1.0.2.1) dosyalarına sahip olmalısın.

*English summary at the bottom.* LarpCity'nin kendi açıklaması: [README.larpcity.md](README.larpcity.md).

## Neler var

- **Türkçe metin** — menüler, görevler, altyazılar, diyaloglar: [emretascii/gta6-tr-yama](https://github.com/emretascii/gta6-tr-yama) (MIT).
- **Büyük başlıklarda Türkçe harfler** (Ğ ğ İ ı Ş ş) — oyunun başlık yazı tiplerinde bu harfler yok. Kurulum, senin kendi `data.rpf` dosyandaki yazı tiplerine bu harfleri, yazı tiplerinin kendi parçalarından (Ç'nin çengeli, Ż'nin noktası, Türkçesi tam bir yazı tipinin yayı) üreterek ekler. Pakette oyundan tek bayt yoktur.
- **Türkçe büyük harf** — oyun etiketleri büyütürken i→İ, ı→I doğru çevrilir (`LARP_TEXT_CASE=tr`).
- **Klavye ve fare** — ekrandaki tuş simgeleri klavye tuşlarını gösterir; fareyle oynanan bulmacalar (kilit açma vb.) fareyle çalışır; uçuş tuşları; Türkçe yerel ayar.
- **Kurulum ve başlatıcı** — ekran kartına ve ekrana göre ayarları kendisi seçer (Series X/S profili, akış bütçesi, DLSS, kare üretimi, çözünürlük).
- **RTX 20/30 kartlarda DLSS kare üretimi** — isteğe bağlı: [sdli1995/dlssg_for_sm86](https://github.com/sdli1995/dlssg_for_sm86) modunu kurar.

Ek içerik (DLC) kilidi açan hiçbir şey içermez.

## Kurulum

1. [Sürümler (Releases)](https://github.com/OpenTurkishLarp/larp-turkce/releases) sayfasından `GTA6-larp-TR-…zip` dosyasını indir ve bir klasöre çıkar (oyun klasörünün yanına koymak en kolayı).
2. `1-KURULUM.bat` dosyasını çalıştır. Kurulum:
   1. oyun klasörünü bulur ve sürümün 1.0.2.1 olduğunu denetler,
   2. DLSS, FSR ve D3D12 çalışma dosyalarını **larp'ın kendi resmi paketinden** alır (aşağıya bak),
   3. `data.rpf` yazı tiplerine Türkçe harfleri ekler (önce `data.rpf.orijinal` yedeği alır),
   4. RTX 20/30 kartta, istersen kare üretimi modunu **yazarının kendi sürüm paketinden** kurar,
   5. Visual C++ çalışma zamanını denetler (yoksa Microsoft'tan indirip kurmayı önerir),
   6. NVIDIA gölgelendirici belleğini karta göre ayarlar (yönetici izni ister),
   7. masaüstüne "GTA VI Turkce" kısayolu koyar.
3. `2-OYNA-TURKCE.bat` ile (ya da kısayolla) oyna. İngilizce için `3-OYNA-INGILIZCE.bat`; elle seçenekler `Diger baslatmalar` klasöründe.

İlk açılışta gölgelendiriciler derlenir: üstteki sayaç %100 olana kadar tuşlar çalışmaz (birkaç dakika).

**Geri almak:** `9-GERI-AL.bat` — `data.rpf`'yi yedekten geri koyar, istersen NVIDIA ayarını kaldırır.

### Kurulumun indirdiği dosyalar

Bunlar başkalarına ait olduğu için pakette yok. Kurulum her birini **sorarak** indirir; dosyanın boyu ve SHA-256 özeti aşağıdakiyle tutmazsa kullanmaz.

| Ne | Nereden | SHA-256 |
|---|---|---|
| NVIDIA DLSS, AMD FSR, Microsoft D3D12 çalışma dosyaları | larp'ın resmi paketi: [larp-v1.3.1-rc.1-windows-FULL.zip](https://github.com/larpcity/larp/releases/tag/v1.3.1-rc.1) (133 MB) | `0de3f815f2f0d19600293763abf1a102852a527bda9d9755606d534559a60819` |
| RTX 20/30 kare üretimi modu (yalnız bu kartlarda, isteğe bağlı) | [dlssg_for_sm86 0.4.3-bugfix2](https://github.com/sdli1995/dlssg_for_sm86/releases/tag/0.4.3-bugfix2) (146 MB) | `032735c063d372d52961ca4583d449fa2f800be74d5d6373da3ee9b574bc0860` |
| Visual C++ 2015-2022 x64 | Microsoft: <https://aka.ms/vs/17/release/vc_redist.x64.exe> | Microsoft imzası denetlenir |

Elle kurmak istersen: larp paketindeki `Larp\bin\dlss`, `fsr` ve `D3D12` klasörlerini bu paketin `bin` klasörüne kopyala; mod için paketteki `version.dll`, `dlssg_sm86.ini` ve `dlssg_sm86\backend|kernels|runtime` klasörlerini `bin\mods` içine koy.

## Yazı tipi aracı nasıl çalışır

`data.rpf` içindeki 6 yazı tipi kütüphanesi (`gfxfontlib_*`) [OpenRage](https://github.com/ragetools/openrage) ile çıkarılır; `glif-tr` başlık yazı tiplerinde (pricedown, pricedown_italic, futura_book, machine_pro, gta_subtract, bookman_oldstyle_bold) Türkçe dilde kullanılmayan Lehçe harf yuvalarını Türkçe harflere çevirir (Ę→Ğ, ę→ğ, Ł→İ, ł→ı, Ś→Ş, ś→ş); kütüphaneler arşive yerinde geri yazılır (arşivin tabloları ve imzası değişmez). Sonuç, bilinen bir özetle doğrulanır; tutmazsa `data.rpf`'ye dokunulmaz.

## Kaynaktan derleme

| Parça | Kaynak | Komut |
|---|---|---|
| `bin\larp.exe` | bu depo, `turkce` dalı (larp v1.3.1-rc.1 + Türkçe değişiklikler) | `cargo build --release -p larp` (Visual Studio 2022 C++ araçları, `DXC` ortam değişkeni: larp belgelerine bak) |
| `araclar\glif-tr.exe` | bu depo, `turkce/glif-tr` | `cargo build --release` |
| `araclar\openrage-cli.exe` | [OpenRage](https://github.com/ragetools/openrage), commit `09ab506` | `cargo build --release --bin openrage-cli` |
| `bin\winmm.dll`, `bin\tr_yama\` | [emretascii/gta6-tr-yama](https://github.com/emretascii/gta6-tr-yama), commit `b69006b` | depodaki talimat |
| kurulum ve başlatıcı betikleri | bu depo, `turkce/paket` | — |

Larp'a yaptığımız değişiklikler: Türkçe büyük harf (`textcase.rs`), yerel ayar (`locale.rs`, xpackage 0x58), tuş istemleri (`promptsremap.rs`, `prompts.rs`), bulmaca fare desteği (`puzzle.rs`, `mouse.rs`), uçuş tuşları (`vehicle.rs`), `LARP_RENDER_SCALE` ve `LARP_PIPELINE_SKIP_UNTIL_MADE`. Ayrıntı: `docs/environment-variables.md`.

## Lisanslar

- larp ve bu çataldaki değişiklikler: GPL-3.0 (`LICENSE`).
- `glif-tr` ve kurulum betikleri: GPL-3.0-or-later.
- OpenRage: MIT. gta6-tr-yama: MIT. Lisans metinleri sürüm paketinin `lisanslar` klasöründe.
- NVIDIA, AMD ve Microsoft dosyaları ve dlssg_for_sm86 modu kendi lisanslarıyla kendi yerlerinden indirilir; bu depoda ve sürüm paketinde yoktur.

Teşekkürler: larp geliştiricileri, emretascii (gta6-tr-yama), sdli1995 (dlssg_for_sm86), OpenRage geliştiricileri.

---

## English summary

A Turkish package for [larp](https://github.com/larpcity/larp), the open-source project that runs the Xbox Series build of GTA VI on Windows. This repository is a fork of larp (GPL-3.0).

**No game files are included or linked.** You need your own legal copy of GTA VI (Xbox Series, build 1.0.2.1).

- Turkish text via [emretascii/gta6-tr-yama](https://github.com/emretascii/gta6-tr-yama) (MIT).
- The missing Turkish letters (Ğ ğ İ ı Ş ş) are added to the game's title fonts **on your machine, from your own `data.rpf`**, using the fonts' own glyph parts (`glif-tr` + OpenRage); the result is verified against a known SHA-256 and the original is backed up.
- Turkish upper-casing, keyboard prompts, mouse support for mouse-driven puzzles, flight keys, an installer and a launcher that pick settings for your GPU.
- NVIDIA/AMD/Microsoft runtime files are taken from larp's own official release, and the optional RTX 20/30 frame-generation mod from its author's release, each downloaded only after you agree and checked against a pinned SHA-256.
- Nothing that unlocks paid add-on content.

Install: download the release zip, extract, run `1-KURULUM.bat`, then `2-OYNA-TURKCE.bat`. Undo: `9-GERI-AL.bat`.
