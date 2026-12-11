# GTA VI — larp Türkçe paketi

[larp (LarpCity)](https://github.com/larpcity/larp) (GTA VI'nin Xbox Series sürümünü Windows'ta çalıştıran açık kaynak proje) için Türkçe paket. Bu depo larp'ın bir çatalıdır; larp'ın kodu ve bizim değişikliklerimiz aynı lisansla (GPL-3.0) burada.

**Oyun dosyası içermez ve oyun dosyasına bağlantı vermez.** Kendi yasal GTA VI (Xbox Series, sürüm 1.0.2.1) dosyalarına sahip olmalısın.

*English summary at the bottom.* LarpCity'nin kendi açıklaması: [README.larpcity.md](README.larpcity.md).

## Neler var

- **Türkçe metin** — menüler, görevler, altyazılar, diyaloglar: [emretascii/gta6-tr-yama](https://github.com/emretascii/gta6-tr-yama) (MIT).
- **Büyük başlıklarda Türkçe harfler** (Ğ ğ İ ı Ş ş) — oyunun başlık yazı tiplerinde bu harfler yok. Kurulum, senin kendi `data.rpf` dosyandaki yazı tiplerine bu harfleri, yazı tiplerinin kendi parçalarından (Ç'nin çengeli, Ż'nin noktası, Türkçesi tam bir yazı tipinin yayı) üreterek ekler. Pakette oyundan tek bayt yoktur.
- **Türkçe büyük harf** — oyun etiketleri büyütürken i→İ, ı→I doğru çevrilir (`LARP_TEXT_CASE=tr`).
- **Klavye ve fare** — ekrandaki tuş simgeleri o anki duruma göre (yaya, araç, menü, telefon) gerçekten iş gören klavye tuşunu gösterir; araç tuşları yalnız oyun o koltuğun kontrollerini (gaz, fren, pedal, gaz kolu) gerçekten çalıştırırken geçerlidir, tekerlekli sandalye gibi yerlerde tuşlar yayadaki gibidir; araçta Tab basılıyken tuşlar yayadaki gibidir (Space eşyayı kullanır); fareyle oynanan bulmacalar (kilit açma vb.) fareyle çalışır; uçuş tuşları; Türkçe yerel ayar.
- **Ayarlar penceresi** — oyun açılmadan önce F10 ayar menüsünün aynısı (ekran, ölçekleme, kare üretimi, kontroller, istemler); ilk açılışta ekran kartına ve ekrana göre önerilen ayarlar seçilir. Oyun metninin dili ve modlar da buradan seçilir; **OYNA** ile oyun başlar.
- **Mod: Protagonist Swap** — Lucia ya da Jason yerine hikâyedeki karakterlerden biriyle oynamak: [Sweet-Victory/protagonist-swap-mod](https://github.com/Sweet-Victory/protagonist-swap-mod) (GPL-3.0). Ayarlar penceresinin Modlar sekmesinden açılır; oyunda F5 menüsü. Karakter değişince bir kez kaydet ve o kaydı yükle.
- **Kurulum** — her şeyi sırayla kurar, ekran kartına göre ayar yapar; **güncelleme** kayıtlara dokunmadan eski kurulumu yeniler.
- **RTX 20/30 kartlarda DLSS kare üretimi** — isteğe bağlı: [sdli1995/dlssg_for_sm86](https://github.com/sdli1995/dlssg_for_sm86) modunu kurar.

Ek içerik (DLC) kilidi açan hiçbir şey içermez.

![Ayarlar penceresi: Kareler sekmesi](turkce/gorseller/baslatici.png)

![Ayarlar penceresi: Modlar sekmesi](turkce/gorseller/baslatici-modlar.png)

## Kurulum

1. [Sürümler (Releases)](https://github.com/OpenTurkishLarp/larp-turkce/releases) sayfasından `GTA6-larp-TR-…zip` dosyasını indir ve bir klasöre çıkar (oyun klasörünün yanına koymak en kolayı).
2. `1-KURULUM.bat` dosyasını çalıştır. Kurulum:
   1. oyun klasörünü bulur ve sürümün 1.0.2.1 olduğunu denetler,
   2. DLSS, FSR ve D3D12 çalışma dosyalarını **larp'ın kendi resmi paketinden** alır (aşağıya bak),
   3. `data.rpf` yazı tiplerine Türkçe harfleri ekler (önce `data.rpf.orijinal` yedeği alır),
   4. RTX 20/30 kartta, istersen kare üretimi modunu **yazarının kendi sürüm paketinden** kurar,
   5. Visual C++ çalışma zamanını denetler (yoksa Microsoft'tan indirip kurmayı önerir),
   6. NVIDIA gölgelendirici belleğini karta göre ayarlar (yönetici izni ister),
   7. masaüstüne ayarlar penceresini açan "GTA VI Turkce" kısayolunu koyar.
3. Masaüstündeki "GTA VI Turkce" kısayoluyla (ya da `2-OYNA.bat`) aç: önce ayarlar penceresi gelir, **OYNA** ile oyun başlar. Oyun metninin dili Oyun sekmesinde; elle seçenekler `Diger baslatmalar` klasöründe.

İlk açılışta gölgelendiriciler derlenir: üstteki sayaç %100 olana kadar tuşlar çalışmaz (birkaç dakika).

**Güncellemek:** yeni zip'i eski klasörün **dışına** çıkar ve `GUNCELLE.bat`'ı çalıştır. Eski kurulumu bulur; kayıtlara (`data`) ve kurulumun indirdiği dosyalara dokunmadan yeniler. larp sürümü değiştiyse gölgelendiriciler ilk açılışta yeniden derlenir.

**Geri almak:** `9-GERI-AL.bat` — `data.rpf`'yi yedekten geri koyar, istersen NVIDIA ayarını kaldırır.

### Kurulumun indirdiği dosyalar

Bunlar başkalarına ait olduğu için pakette yok. Kurulum her birini **sorarak** indirir; dosyanın boyu ve SHA-256 özeti aşağıdakiyle tutmazsa kullanmaz.

| Ne | Nereden | SHA-256 |
|---|---|---|
| NVIDIA DLSS, AMD FSR, Microsoft D3D12 çalışma dosyaları | larp'ın resmi paketi: [larp-v1.3.1-rc.4-windows-FULL.zip](https://github.com/larpcity/larp/releases/tag/v1.3.1-rc.4) (133 MB) | `472225c05981ab0f7782abb4a5a41bf082a5a736b6d083bebc2f249c25059c6b` |
| RTX 20/30 kare üretimi modu (yalnız bu kartlarda, isteğe bağlı) | [dlssg_for_sm86 0.4.3-bugfix2](https://github.com/sdli1995/dlssg_for_sm86/releases/tag/0.4.3-bugfix2) (146 MB) | `032735c063d372d52961ca4583d449fa2f800be74d5d6373da3ee9b574bc0860` |
| Visual C++ 2015-2022 x64 | Microsoft: <https://aka.ms/vs/17/release/vc_redist.x64.exe> | Microsoft imzası denetlenir |

Elle kurmak istersen: larp paketindeki `Larp\bin\dlss`, `fsr` ve `D3D12` klasörlerini bu paketin `bin` klasörüne kopyala; mod için paketteki `version.dll`, `dlssg_sm86.ini` ve `dlssg_sm86\backend|kernels|runtime` klasörlerini `bin\mods` içine koy.

## Yazı tipi aracı nasıl çalışır

`data.rpf` içindeki 6 yazı tipi kütüphanesi (`gfxfontlib_*`) [OpenRage](https://github.com/ragetools/openrage) ile çıkarılır; `glif-tr` başlık yazı tiplerinde (pricedown, pricedown_italic, futura_book, machine_pro, gta_subtract, bookman_oldstyle_bold) Türkçe dilde kullanılmayan Lehçe harf yuvalarını Türkçe harflere çevirir (Ę→Ğ, ę→ğ, Ł→İ, ł→ı, Ś→Ş, ś→ş); kütüphaneler arşive yerinde geri yazılır (arşivin tabloları ve imzası değişmez). Sonuç, bilinen bir özetle doğrulanır; tutmazsa `data.rpf`'ye dokunulmaz.

## Kaynaktan derleme

| Parça | Kaynak | Komut |
|---|---|---|
| `bin\larp.exe`, `bin\shader-replace\` | bu depo, `turkce` dalı (larp v1.3.1-rc.4 + Türkçe değişiklikler) | `cargo build --release -p larp` (Visual Studio 2022 C++ araçları, `DXC` ortam değişkeni: larp belgelerine bak) |
| `araclar\glif-tr.exe` | bu depo, `turkce/glif-tr` | `cargo build --release` |
| `araclar\openrage-cli.exe` | [OpenRage](https://github.com/ragetools/openrage), commit `09ab506` | `cargo build --release --bin openrage-cli` |
| `bin\winmm.dll`, `bin\tr_yama\` | [emretascii/gta6-tr-yama](https://github.com/emretascii/gta6-tr-yama), commit `b69006b` | depodaki talimat |
| `modlar\protagonist-swap\protagonist-swap.dll` | [Sweet-Victory/protagonist-swap-mod](https://github.com/Sweet-Victory/protagonist-swap-mod), commit `f7218a0`, değiştirilmeden | depodaki talimat |
| kurulum, başlatıcı ve ayarlar penceresi betikleri, mod tanımı | bu depo, `turkce/paket` | — |

Larp'a yaptığımız değişiklikler: Türkçe büyük harf ve yabancı özel adlar listesi (`textcase.rs`, `textcase_names.txt`), yerel ayar (`locale.rs`, xpackage 0x58), o anki duruma göre tuş istemleri (`mouse.rs`, `prompts.rs`, `promptsremap.rs`), bulmaca fare desteği (`puzzle.rs`), uçuş tuşları, araçta Tab ile yaya tuşları ve koltuk tuşlarının oyunun canlı koltuk girdilerinden seçilmesi (`vehicle.rs`), ayarlar penceresi için `launcher-info` / `launcher-set` (`settings/launcher.rs`), modların klasörü `LARP_MODS_DIR` (`mods.rs`), Türkçe çeviriler (`locales/tr.json`), `LARP_RENDER_SCALE` ve `LARP_PIPELINE_SKIP_UNTIL_MADE`. Ayrıntı: `docs/environment-variables.md`.

## Lisanslar

- larp ve bu çataldaki değişiklikler: GPL-3.0 (`LICENSE`).
- `glif-tr` ve kurulum betikleri: GPL-3.0-or-later.
- OpenRage: MIT. gta6-tr-yama: MIT. Protagonist Swap: GPL-3.0. Lisans metinleri sürüm paketinin `lisanslar` klasöründe.
- NVIDIA, AMD ve Microsoft dosyaları ve dlssg_for_sm86 modu kendi lisanslarıyla kendi yerlerinden indirilir; bu depoda ve sürüm paketinde yoktur.

Teşekkürler: larp geliştiricileri, emretascii (gta6-tr-yama), Sweet-Victory (protagonist-swap-mod), sdli1995 (dlssg_for_sm86), OpenRage geliştiricileri.

---

## English summary

A Turkish package for [larp](https://github.com/larpcity/larp), the open-source project that runs the Xbox Series build of GTA VI on Windows. This repository is a fork of larp (GPL-3.0).

**No game files are included or linked.** You need your own legal copy of GTA VI (Xbox Series, build 1.0.2.1).

- Turkish text via [emretascii/gta6-tr-yama](https://github.com/emretascii/gta6-tr-yama) (MIT).
- The missing Turkish letters (Ğ ğ İ ı Ş ş) are added to the game's title fonts **on your machine, from your own `data.rpf`**, using the fonts' own glyph parts (`glif-tr` + OpenRage); the result is verified against a known SHA-256 and the original is backed up.
- Turkish upper-casing, context-aware keyboard prompts, mouse support for mouse-driven puzzles, flight keys.
- A settings window before the game starts (the same settings as the in-game F10 menu, recommended values for your GPU and display), with text language and mod selection.
- One mod: [Protagonist Swap](https://github.com/Sweet-Victory/protagonist-swap-mod) (GPL-3.0), off by default.
- NVIDIA/AMD/Microsoft runtime files are taken from larp's own official release, and the optional RTX 20/30 frame-generation mod from its author's release, each downloaded only after you agree and checked against a pinned SHA-256.
- Nothing that unlocks paid add-on content.

Install: download the release zip, extract, run `1-KURULUM.bat`, then open the "GTA VI Turkce" shortcut (or `2-OYNA.bat`): the settings window opens, press OYNA. Update: extract the new zip elsewhere and run `GUNCELLE.bat`. Undo: `9-GERI-AL.bat`.
