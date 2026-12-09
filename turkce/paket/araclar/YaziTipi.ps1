# Turkce yazi tipi yamasi (GTA VI 1.0.2.1, data.rpf).
# Oyunun kendi data.rpf'sinden 6 yazi tipi kutuphanesini cikarir (OpenRage), buyuk baslik yazi tiplerine eksik
# Turkce harfleri (G/g-breve, I-nokta, noktasiz i, S/s-cengel) yazi tiplerinin kendi parcalarindan ekler (glif-tr),
# kutuphaneleri arsive yerinde geri yazar (OpenRage rpf9 patch: arsivin tablolari bayt bayt ayni kalir).
# Pakette oyundan hicbir veri yoktur: her sey kullanicinin kendi dosyasindan, kendi bilgisayarinda uretilir.
# Sonuc, bilinen ozetle (SHA-256) dogrulanir; tutmazsa data.rpf'ye dokunulmaz.

$script:YaziTipiOrijinalSha = 'E5AF629EF458BB7BE55CAE3DC890C69613C8028060AC765D54A4CCD73991640C'
$script:YaziTipiYamaliSha = 'B6E4E9A7AFF8AAB42F8698DC706E66268F48E761BFC95DF360C5601D82B3149E'
# data.rpf icindeki yazi tipi arsivi ve 6 kutuphanesi (adlari temiz bir bilgisayarda cozulmedigi icin ozetle):
# jefigs, japanese, efigs, chinese_traditional, chinese_simplified, korean
$script:YaziTipiArsiv = 'hash_3684a0e01062e673'
$script:YaziTipiKutuphaneler = @('hash_ed9774cf8a0ba8f0', 'hash_1d069cd59c27ed5d', 'hash_59491bd4a284bc97',
    'hash_031b98c0ca4e8770', 'hash_a5cad0ddd057bfdd', 'hash_bf57ad23ea1f2261')

function Get-DosyaOzeti([string]$Yol) {
    (Get-FileHash -LiteralPath $Yol -Algorithm SHA256).Hash
}

# Bir araci calistirir; ciktisini gunluge yazar, cikis kodunu dondurur.
function Invoke-YaziTipiAraci([string]$Exe, [string[]]$Argumanlar, [string]$Gunluk) {
    $onceki = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Exe @Argumanlar *>> $Gunluk
        return $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $onceki
    }
}

# data.rpf'nin durumu: 'orijinal', 'yamali' ya da 'baska'.
function Get-YaziTipiDurumu([string]$Oyun) {
    $ozet = Get-DosyaOzeti (Join-Path $Oyun 'data.rpf')
    if ($ozet -eq $script:YaziTipiYamaliSha) { return 'yamali' }
    if ($ozet -eq $script:YaziTipiOrijinalSha) { return 'orijinal' }
    return 'baska'
}

# Yamayi uygular. Dondurdugu: 'zaten' (onceden yamali), 'uygulandi' ya da 'dokunulmadi' (data.rpf ne orijinal ne
# yamali). Hata olursa data.rpf orijinal haliyle kalir ve hata firlatilir.
# $Araclar: openrage-cli.exe ve glif-tr.exe'nin klasoru.
function Invoke-YaziTipiYamasi([string]$Oyun, [string]$Araclar) {
    $rpf = Join-Path $Oyun 'data.rpf'
    $yedek = Join-Path $Oyun 'data.rpf.orijinal'
    $exe = Join-Path $Oyun 'game_scarlett_master.exe'
    $orc = Join-Path $Araclar 'openrage-cli.exe'
    $glif = Join-Path $Araclar 'glif-tr.exe'
    foreach ($gerek in $rpf, $exe, $orc, $glif) {
        if (-not (Test-Path -LiteralPath $gerek)) { throw "bulunamadi: $gerek" }
    }

    $durum = Get-YaziTipiDurumu $Oyun
    if ($durum -eq 'yamali') { return 'zaten' }
    if ($durum -ne 'orijinal') { return 'dokunulmadi' }

    $bos = (New-Object IO.DriveInfo ([IO.Path]::GetPathRoot((Resolve-Path -LiteralPath $Oyun).Path))).AvailableFreeSpace
    if ($bos -lt 1100MB) { throw 'oyunun surucusunde yer yok (yedek ve gecici dosya icin 1,1 GB gerekli)' }

    if (-not ((Test-Path -LiteralPath $yedek) -and ((Get-DosyaOzeti $yedek) -eq $script:YaziTipiOrijinalSha))) {
        Copy-Item -LiteralPath $rpf -Destination $yedek -Force
        if ((Get-DosyaOzeti $yedek) -ne $script:YaziTipiOrijinalSha) { throw 'yedek dogrulanamadi' }
    }

    $is = Join-Path $Oyun '_tr_yazitipi_gecici'
    if (Test-Path -LiteralPath $is) { Remove-Item -LiteralPath $is -Recurse -Force }
    $null = New-Item -ItemType Directory -Path (Join-Path $is 'openrage'), (Join-Path $is 'tr')
    $gunluk = Join-Path $is 'gunluk.txt'
    $oncekiAyar = $env:OPENRAGE_CONFIG_DIR
    $env:OPENRAGE_CONFIG_DIR = Join-Path $is 'openrage'   # OpenRage AppData'ya bir sey yazmasin
    try {
        # 1. kutuphaneleri cikar
        $kod = Invoke-YaziTipiAraci $orc @('rpf9', 'extract', $rpf, (Join-Path $is 'orijinal'), $script:YaziTipiArsiv, '--exe', $exe) $gunluk
        if ($kod -ne 0) { throw "yazi tipleri cikarilamadi (OpenRage cikis kodu $kod)" }
        # 2. Turkce harfleri ekle
        $yamaArg = @()
        foreach ($k in $script:YaziTipiKutuphaneler) {
            $girdi = Join-Path (Join-Path $is 'orijinal') $k
            $cikti = Join-Path (Join-Path $is 'tr') $k
            if (-not (Test-Path -LiteralPath $girdi)) { throw "kutuphane cikmadi: $k" }
            $kod = Invoke-YaziTipiAraci $glif @($girdi, $cikti) $gunluk
            if ($kod -ne 0) { throw "glif-tr basaramadi: $k (cikis kodu $kod)" }
            $yamaArg += @('--entry', "$($script:YaziTipiArsiv)/$k", '--with', $cikti)
        }
        # 3. arsive yerinde yaz (data.rpf okunur, sonuc yeni dosyaya)
        $yeni = Join-Path $is 'data.rpf.yeni'
        $kod = Invoke-YaziTipiAraci $orc (@('rpf9', 'patch', $rpf) + $yamaArg + @('--out', $yeni, '--exe', $exe)) $gunluk
        if ($kod -ne 0) { throw "yazi tipleri arsive yazilamadi (OpenRage cikis kodu $kod)" }
        # 4. dogrula, sonra yerine koy
        if ((Get-DosyaOzeti $yeni) -ne $script:YaziTipiYamaliSha) { throw 'uretilen data.rpf beklenen ozetle tutmadi' }
        (Get-Item -LiteralPath $rpf).IsReadOnly = $false
        Move-Item -LiteralPath $yeni -Destination $rpf -Force
        if ((Get-YaziTipiDurumu $Oyun) -ne 'yamali') { throw 'yerine konan data.rpf dogrulanamadi' }
        return 'uygulandi'
    } catch {
        if ((Test-Path -LiteralPath $yedek) -and ((Get-YaziTipiDurumu $Oyun) -ne 'orijinal')) {
            Copy-Item -LiteralPath $yedek -Destination $rpf -Force
        }
        $ayrinti = if (Test-Path -LiteralPath $gunluk) { " (ayrinti: $gunluk)" } else { '' }
        throw "$_$ayrinti"
    } finally {
        $env:OPENRAGE_CONFIG_DIR = $oncekiAyar
        if ((Get-YaziTipiDurumu $Oyun) -eq 'yamali') { Remove-Item -LiteralPath $is -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

# Yamayi geri alir: data.rpf'yi yedekten (data.rpf.orijinal) geri koyar.
function Undo-YaziTipiYamasi([string]$Oyun) {
    $rpf = Join-Path $Oyun 'data.rpf'
    $yedek = Join-Path $Oyun 'data.rpf.orijinal'
    if (-not (Test-Path -LiteralPath $yedek)) { return 'yedek yok' }
    if ((Get-DosyaOzeti $yedek) -ne $script:YaziTipiOrijinalSha) { return 'yedek orijinal degil' }
    if ((Get-YaziTipiDurumu $Oyun) -eq 'orijinal') { return 'zaten orijinal' }
    (Get-Item -LiteralPath $rpf).IsReadOnly = $false
    Copy-Item -LiteralPath $yedek -Destination $rpf -Force
    if ((Get-YaziTipiDurumu $Oyun) -ne 'orijinal') { throw 'geri alma dogrulanamadi' }
    return 'geri alindi'
}
