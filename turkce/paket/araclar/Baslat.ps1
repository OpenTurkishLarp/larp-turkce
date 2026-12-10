# GTA VI - larp Turkce paketi: baslatici (klavye + fare, GTA V tuslari, Turkce metin).
# Ayarlar ekran kartina gore kendiliginden secilir ('oto'); bir secenek verilirse o gecerli:
#   -Profil oto|series-x|series-s      (oto: 16 GB+ Series X; 12 GB Series X + akis butcesi 3000; 8-10 GB Series S + 2500)
#   -FG oto|off|2x|fsr|mvfg|rtx2030     (oto: RTX 40/50 DLSS 2x; RTX 20/30 rtx2030 = DLSS kare uretimi modu
#                                        (bin\mods, NVIDIA surucusu R580+; olmazsa FSR); fsr = AMD FSR kare uretimi;
#                                        mvfg = larp'in kendi uretimi)
#   -Cozunurluk oto|1080p|1440p|4k|3440x1440|5120x1440   (oto: ekranin kendi cozunurlugu; genis ekranlar dahil)
#   -Olcek oto|dlss|native              (oto: DLSS; native = olceklemesiz, ekran boyunda cizim, kare uretimi olmaz)
#   -Kalite oto|quality|balanced|performance   (DLSS cizim boyu; oto: Kalite, 4K'da Performans)
#   -Dil tr|en, -Fps 30|40|60, -Kuru (yalniz secilen ayarlari yazar, oyunu acmaz)
# Baslatici penceresi (GTA6-Baslatici.ps1) bunu -Menuden ile acar: ekran, olcekleme, kare uretimi, konsol, kontrol ve
# istem ayarlarini F10'un dosyalarindan larp kendisi okur (ortam degiskeni / komut satiri onlari ezmez);
# -Modlar secilen mod klasorleri, -ModOrtam onlarin 'AD=deger' ortami, -Sessiz gizli pencerede beklenmedik
# kapanista uyari kutusu. -IlkAyar: ilk acilista bu karta ve ekrana gore onerilenleri F10'un dosyalarina yazar.
# Oyun ici: F10 larp ayarlari, F9 ust bilgi, F7 birinci sahis, Alt+Enter tam ekran. Oyun ici kontrol semasi "Klasik".
param(
    [ValidateSet('oto', 'series-x', 'series-s')] [string]$Profil = 'oto',
    [ValidateSet('oto', 'off', '2x', 'fsr', 'mvfg', 'rtx2030')] [string]$FG = 'oto',
    [ValidateSet('oto', '1080p', '1440p', '4k', '3440x1440', '5120x1440')] [string]$Cozunurluk = 'oto',
    [ValidateSet('oto', 'dlss', 'native')] [string]$Olcek = 'oto',
    [ValidateSet('oto', 'quality', 'balanced', 'performance')] [string]$Kalite = 'oto',
    [ValidateSet('tr', 'en')] [string]$Dil = 'tr',
    [ValidateSet('30', '40', '60')] [string]$Fps = '60',
    [switch]$Kuru,
    [switch]$Menuden,
    [switch]$Sessiz,
    [string[]]$Modlar = @(),
    [string[]]$ModOrtam = @(),
    [switch]$IlkAyar
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Ortak.ps1')
$kok = $Script:Kok
$bin = Join-Path $kok 'bin'

$oyunKlasoru = Get-KayitliOyunKlasoru
if (-not $oyunKlasoru) {
    Yaz 'Oyun klasoru kayitli degil: once 1-KURULUM.bat calistir.' 'Red'
    exit 1
}
$oyun = Join-Path $oyunKlasoru 'game_scarlett_master.exe'

# --- Karta gore ayar ---
$kart = Get-EkranKarti
$oneri = Get-OnerilenAyar $kart
$konsol = if ($Profil -eq 'oto') { $oneri.Konsol } else { $Profil }
$butce = 0
if ($Profil -eq 'oto') { $butce = $oneri.AkisButcesi }
elseif ($konsol -eq 'series-s' -and $kart.BellekMB -lt 11000) { $butce = 2500 }
elseif ($konsol -eq 'series-x' -and $kart.BellekMB -lt 15000) { $butce = 3000 }
$fgSecim = if ($FG -eq 'oto') { $oneri.FG } else { $FG }
if ($Olcek -eq 'oto') { $Olcek = 'dlss' }
if ($Olcek -eq 'native' -and $fgSecim -ne 'off') { $fgSecim = 'off' }  # kare uretimi olceklemesiz calismaz
# RTX 20/30: DLSS kare uretimi kartta yok; bin\mods'taki mod (github.com/sdli1995/dlssg_for_sm86, MIT + ikili
# cekirdekler) onu bu kartlarda calistirir. NVIDIA surucusu R580'den eskiyse mod kare uretimini kapatir: FSR.
if ($fgSecim -eq '2x' -and $kart.RtxNesli -ge 20 -and $kart.RtxNesli -lt 40) { $fgSecim = 'rtx2030' }
$modKlasoru = Join-Path $bin 'mods'
if ($fgSecim -eq 'rtx2030') {
    if (-not (Test-Path -LiteralPath (Join-Path $modKlasoru 'version.dll'))) {
        Yaz 'bin\mods\version.dll yok: DLSS kare uretimi modu kurulmamis; FSR kare uretimi kullaniliyor.' 'Yellow'
        $fgSecim = 'fsr'
    } elseif ($kart.Surucu -gt 0 -and $kart.Surucu -lt 580) {
        Yaz ("NVIDIA surucusu {0}: DLSS kare uretimi modu R580 ya da yenisini ister; FSR kare uretimi kullaniliyor. Surucuyu guncellersen mod calisir." -f $kart.Surucu) 'Yellow'
        $fgSecim = 'fsr'
    }
}
if ($Cozunurluk -eq 'oto') {
    $ekran = Get-EkranBoyu
    $w = $ekran.Genislik; $h = $ekran.Yukseklik
    $Cozunurluk = if ($h -eq 1440 -and $w -ge 5120) { '5120x1440' }
        elseif ($h -eq 1440 -and $w -ge 3440) { '3440x1440' }
        elseif ($h -ge 2160 -and $kart.BellekMB -ge 11000) { '4k' }
        elseif ($h -ge 1440) { '1440p' }
        else { '1080p' }
    Yaz "Ekran: ${w}x${h} -> $Cozunurluk"
}
if ($Kalite -eq 'oto') { $Kalite = if ($Cozunurluk -eq '4k' -or $kart.BellekMB -lt 7000) { 'performance' } else { 'quality' } }

foreach ($k in 'cache', 'data', 'logs') { New-Item -ItemType Directory -Force (Join-Path $kok $k) | Out-Null }

# --- Ilk acilis (baslatici penceresi): karta ve ekrana gore onerilenler F10'un dosyalarina bir kez ---
if ($IlkAyar) {
    $coz = @{ '1080p' = '1920x1080'; '1440p' = '2560x1440'; '4k' = '3840x2160'; '3440x1440' = '3440x1440'; '5120x1440' = '5120x1440' }[$Cozunurluk]
    $deger = @("console=$konsol", 'display_mode=borderless', 'vehicle_auto_center=auto', 'controls=auto', 'prompts=auto',
        "resolution=$coz", "frame_rate=$Fps", 'upscaler=dlss', "upscaler_mode=$Kalite")
    # Akis butcesi yazilmaz: larp 1.3.1 onu karta gore kendisi secer (10 GB alti kartta bellegin ucte biri).
    $deger += switch ($fgSecim) {
        '2x' { @('frame_generation=2x', 'frame_generator=dlss') }
        # RTX 20/30: uretici adlanmaz; bin\mods'taki mod DLSS'i acarsa DLSS, acamazsa larp FSR'ye gecer.
        'rtx2030' { @('frame_generation=2x', 'frame_generator=default') }
        'fsr' { @('frame_generation=2x', 'frame_generator=fsr') }
        'mvfg' { @('frame_generation=2x', 'frame_generator=mvfg') }
        default { @('frame_generation=off') }
    }
    $env:LARP_DATA_DIR = Join-Path $kok 'data'
    $env:LARP_CONTROLS_INI = Join-Path $kok 'controls.ini'
    $ErrorActionPreference = 'Continue'
    $cikti = & $Script:LarpExe launcher-set --exe $oyun @deger 2>&1 | ForEach-Object { "$_" }
    $isaret = Join-Path $kok 'data\baslatici_gecis.txt'
    [IO.File]::WriteAllLines($isaret, @("Ilk acilis: bu bilgisayara gore yazildi $(Get-Date -Format s) (cikis kodu $LASTEXITCODE)") + $deger + $cikti, [Text.UTF8Encoding]::new($false))
    exit 0
}

# --- Ortam (gelistiricinin kendi kurulumuyla ayni) ---
$env:LARP_CACHE_DIR = Join-Path $kok 'cache'
$env:LARP_DATA_DIR = Join-Path $kok 'data'
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_CONTROLS_INI = Join-Path $kok 'controls.ini'
$env:LARP_MOUSE_CAMERA = 'direct'
Remove-Item env:LARP_MAP_MOUSE -ErrorAction SilentlyContinue
if ($Menuden) {
    # Bunlari F10'un dosyalari verir (baslatici penceresi ya da oyun ici F10).
    foreach ($d in 'LARP_CONTROLS', 'LARP_PROMPTS', 'LARP_KEYBOARD_DRIVING', 'LARP_VEHICLE_AUTO_CENTER', 'LARP_DISPLAY_MODE') {
        Remove-Item "env:$d" -ErrorAction SilentlyContinue
    }
} else {
    $env:LARP_CONTROLS = 'mnk'
    $env:LARP_PROMPTS = 'keys'
    $env:LARP_KEYBOARD_DRIVING = '1'
    $env:LARP_VEHICLE_AUTO_CENTER = 'auto'
    $env:LARP_DISPLAY_MODE = 'borderless'
}
Remove-Item env:LARP_PRELOAD_THREADS -ErrorAction SilentlyContinue  # larp bellege gore kendisi secer
$env:LARP_LOCALE = 'en-US'
$env:LARP_PIPELINE_WAIT_MS = '8'
$env:LARP_PIPELINE_SKIP_UNTIL_MADE = '1'
Remove-Item env:LARP_LOG -ErrorAction SilentlyContinue
# Turkce metin (github.com/emretascii/gta6-tr-yama, MIT): bin\winmm.dll + bin\tr_yama.
$trIni = Join-Path $bin 'tr_yama\tr_yama.ini'
if (Test-Path -LiteralPath $trIni) {
    $ini = [IO.File]::ReadAllText($trIni, [Text.Encoding]::UTF8)
    $ini = $ini -replace '(?m)^enabled\s*=\s*\d', ('enabled = ' + $(if ($Dil -eq 'tr') { '1' } else { '0' }))
    $ini = $ini -replace '(?m)^safe_font\s*=\s*\d', 'safe_font = 0'
    [IO.File]::WriteAllText($trIni, $ini, [Text.UTF8Encoding]::new($false))
}
if ($Dil -eq 'tr') { $env:LARP_TEXT_CASE = 'tr' } else { Remove-Item env:LARP_TEXT_CASE -ErrorAction SilentlyContinue }
foreach ($d in 'LARP_UPSCALER', 'LARP_UPSCALER_SCALE', 'LARP_RENDER_SCALE', 'LARP_FRAME_GENERATION', 'LARP_FRAME_GENERATOR', 'LARP_RESOLUTION', 'LARP_FRAME_RATE') {
    Remove-Item "env:$d" -ErrorAction SilentlyContinue
}
# F10'un dosyasindaki bir deger (data\<oyun>\settings.ini; yoksa 'default').
function Get-F10Degeri([string]$Anahtar) {
    $f = Get-ChildItem -LiteralPath (Join-Path $kok 'data') -Filter 'settings.ini' -Recurse -Depth 1 -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($f) {
        foreach ($l in [IO.File]::ReadAllLines($f.FullName)) { if ($l -match ('^\s*' + [regex]::Escape($Anahtar) + '\s*=\s*(\S+)')) { return $Matches[1] } }
    }
    'default'
}
if ($Menuden) {
    # Kare uretimi F10'dan; RTX 20/30'da DLSS kare uretimi modu (bin\mods) ona gore yuklenir.
    $fgF10 = Get-F10Degeri 'frame_generation'; $ureticiF10 = Get-F10Degeri 'frame_generator'
    $fgSecim = if ($fgF10 -eq 'off') { 'off' } elseif ($ureticiF10 -in 'fsr', 'mvfg', 'ditto') { $ureticiF10 }
        elseif ($kart.RtxNesli -ge 20 -and $kart.RtxNesli -lt 40) { 'rtx2030' } else { $ureticiF10 }
    if ($fgSecim -eq 'rtx2030') {
        if (-not (Test-Path -LiteralPath (Join-Path $modKlasoru 'version.dll'))) {
            Yaz 'bin\mods\version.dll yok: DLSS kare uretimi modu kurulmamis; FSR kare uretimi kullaniliyor.' 'Yellow'
            $fgSecim = 'fsr'; $env:LARP_FRAME_GENERATOR = 'fsr'
        } elseif ($kart.Surucu -gt 0 -and $kart.Surucu -lt 580) {
            Yaz ("NVIDIA surucusu {0}: DLSS kare uretimi modu R580 ya da yenisini ister; FSR kare uretimi kullaniliyor." -f $kart.Surucu) 'Yellow'
            $fgSecim = 'fsr'; $env:LARP_FRAME_GENERATOR = 'fsr'
        }
    }
} elseif ($Olcek -eq 'native') {
    $env:LARP_UPSCALER = 'off'        # DLSS yok
    $env:LARP_RENDER_SCALE = '1/1'    # oyunun cizim boyu = cikis boyu
} else {
    $env:LARP_UPSCALER = 'dlss'
    $env:LARP_UPSCALER_SCALE = @{ quality = '0.667'; balanced = '0.58'; performance = '0.5' }[$Kalite]
}
if (-not $Menuden) {
$env:LARP_RESOLUTION = $Cozunurluk
$env:LARP_FRAME_RATE = $Fps
switch ($fgSecim) {
    '2x' { $env:LARP_FRAME_GENERATION = '2x'; $env:LARP_FRAME_GENERATOR = 'dlss' }
    # Uretici adlanmaz: mod DLSS'i acarsa DLSS, acamazsa larp kendisi FSR'ye gecer.
    'rtx2030' { $env:LARP_FRAME_GENERATION = '2x' }
    'fsr' { $env:LARP_FRAME_GENERATION = '2x'; $env:LARP_FRAME_GENERATOR = 'fsr' }
    'mvfg' { $env:LARP_FRAME_GENERATION = '2x'; $env:LARP_FRAME_GENERATOR = 'mvfg' }
    default { $env:LARP_FRAME_GENERATION = 'off' }
}
}
# Modlar: bin\mods (DLSS kare uretimi modu) yalniz RTX 20/30 yolunda, baslaticida secilen modlar (-Modlar) her zaman.
# LARP_MODS_DIR larp'in kendi mod klasorlerinin yerine gecer; hic mod yoksa larp hicbirini yuklemez.
$modDizinleri = @($Modlar | Where-Object { $_ })
if ($fgSecim -eq 'rtx2030') { $modDizinleri = @($modKlasoru) + $modDizinleri }
Remove-Item env:LARP_MODS_DIR -ErrorAction SilentlyContinue
if ($modDizinleri.Count -gt 0) {
    Remove-Item env:LARP_NO_MODS -ErrorAction SilentlyContinue
    $env:LARP_MODS_DIR = ($modDizinleri -join ';')
} else { $env:LARP_NO_MODS = '1' }
foreach ($o in $ModOrtam) {
    $ad, $deger = $o -split '=', 2
    if ($ad) { Set-Item "env:$($ad.Trim())" $deger }
}

$arg = @('run', $oyun)
if (-not $Menuden) {
    # -Menuden: konsol profilini ve akis butcesini F10'un dosyasi verir (komut satiri onu ezerdi).
    $arg += @('--console', $konsol)
    if ($butce -gt 0) { $arg += @('--stream-budget', "$butce") }
}
$arg += '--execute'
# Gunluk adi ve ozet satiri icin (dogrulamali parametrelere baska deger atanamaz).
$olcekGoster = $Olcek; $cozGoster = $Cozunurluk
if ($Menuden) { $konsol = 'menu'; $butce = 0; $olcekGoster = 'menu'; $cozGoster = 'F10' }

$butceYazi = if ($butce) { ", akis butcesi $butce MB" } else { '' }
$olcekYazi = if ($olcekGoster -eq 'native') { 'olceklemesiz' } elseif ($olcekGoster -eq 'menu') { 'F10 ayarlari' } else { "DLSS $Kalite" }
$surucuYazi = if ($kart.Surucu -gt 0) { ", surucu $($kart.Surucu)" } else { '' }
Yaz "GTA VI - larp: $($kart.Ad) $([math]::Round($kart.BellekMB / 1024, 1)) GB$surucuYazi -> $konsol$butceYazi, $cozGoster, $olcekYazi, kare uretimi $fgSecim, $Fps fps, dil $Dil" 'Cyan'
if ($Kuru) { Yaz ("larp " + ($arg -join ' ')); exit 0 }

# Eski gunlukler: son 10'u kalir.
$logKlasoru = Join-Path $kok 'logs'
Get-ChildItem -LiteralPath $logKlasoru -Filter '*.log' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending |
    Select-Object -Skip 10 | Remove-Item -Force -ErrorAction SilentlyContinue
$log = Join-Path $logKlasoru ('larp-{0}-{1}-{2}-fg{3}-{4:yyyyMMdd-HHmmss}.log' -f $konsol, $Dil, $olcekGoster, $fgSecim, (Get-Date))
Yaz "Gunluk: $log"
Yaz 'Ilk acilista ustteki derleme sayaci %100 olana kadar tuslar calismaz.'
Push-Location $kok
try {
    # larp bilgi satirlarini stderr'e yaziyor; PowerShell 5.1 bunlari hata saymasin.
    $ErrorActionPreference = 'Continue'
    & $Script:LarpExe @arg 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath $log
    $kod = $LASTEXITCODE
    Yaz "larp cikis kodu: $kod"
    if ($Sessiz -and -not (Select-String -Path $log -Pattern 'title: ending' -Quiet)) {
        Add-Type -AssemblyName PresentationFramework
        [Windows.MessageBox]::Show("Oyun beklenmedik biçimde kapandı (larp çıkış kodu $kod).`n`nGünlük: $log", 'GTA VI', 'OK', 'Warning') | Out-Null
    }
    if ($LASTEXITCODE -eq -2005270523) { Yaz 'Ekran karti hatasi (0x887A0005): 1-KURULUM.bat ile nv-profile ayarini yap; Diger baslatmalar\TR-Series-S.bat ile dene.' 'Yellow' }
    elseif ($LASTEXITCODE -eq -1073740791) { Yaz 'Ekran karti bellegi yetmedi ya da yanlis kart: Diger baslatmalar\TR-Series-S.bat ile dene.' 'Yellow' }
} finally {
    Pop-Location
}
