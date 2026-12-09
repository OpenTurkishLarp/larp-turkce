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
# Oyun ici: F10 larp ayarlari, F9 ust bilgi, F7 birinci sahis, Alt+Enter tam ekran. Oyun ici kontrol semasi "Klasik".
param(
    [ValidateSet('oto', 'series-x', 'series-s')] [string]$Profil = 'oto',
    [ValidateSet('oto', 'off', '2x', 'fsr', 'mvfg', 'rtx2030')] [string]$FG = 'oto',
    [ValidateSet('oto', '1080p', '1440p', '4k', '3440x1440', '5120x1440')] [string]$Cozunurluk = 'oto',
    [ValidateSet('oto', 'dlss', 'native')] [string]$Olcek = 'oto',
    [ValidateSet('oto', 'quality', 'balanced', 'performance')] [string]$Kalite = 'oto',
    [ValidateSet('tr', 'en')] [string]$Dil = 'tr',
    [ValidateSet('30', '40', '60')] [string]$Fps = '60',
    [switch]$Kuru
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

# --- Ortam (gelistiricinin kendi kurulumuyla ayni) ---
$env:LARP_CACHE_DIR = Join-Path $kok 'cache'
$env:LARP_DATA_DIR = Join-Path $kok 'data'
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_CONTROLS = 'mnk'
$env:LARP_CONTROLS_INI = Join-Path $kok 'controls.ini'
$env:LARP_PROMPTS = 'keys'
$env:LARP_MOUSE_CAMERA = 'direct'
$env:LARP_KEYBOARD_DRIVING = '1'
$env:LARP_VEHICLE_AUTO_CENTER = 'auto'
Remove-Item env:LARP_MAP_MOUSE -ErrorAction SilentlyContinue
$env:LARP_DISPLAY_MODE = 'borderless'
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
if ($Olcek -eq 'native') {
    $env:LARP_UPSCALER = 'off'        # DLSS yok
    $env:LARP_RENDER_SCALE = '1/1'    # oyunun cizim boyu = cikis boyu
} else {
    $env:LARP_UPSCALER = 'dlss'
    $env:LARP_UPSCALER_SCALE = @{ quality = '0.667'; balanced = '0.58'; performance = '0.5' }[$Kalite]
}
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
# bin\mods (DLSS kare uretimi modu) yalniz RTX 20/30 yolunda yuklenir; baska her kartta ve secimde kapali.
if ($fgSecim -eq 'rtx2030') { Remove-Item env:LARP_NO_MODS -ErrorAction SilentlyContinue } else { $env:LARP_NO_MODS = '1' }

$arg = @('run', $oyun, '--console', $konsol)
if ($butce -gt 0) { $arg += @('--stream-budget', "$butce") }
$arg += '--execute'

$butceYazi = if ($butce) { ", akis butcesi $butce MB" } else { '' }
$olcekYazi = if ($Olcek -eq 'native') { 'olceklemesiz' } else { "DLSS $Kalite" }
$surucuYazi = if ($kart.Surucu -gt 0) { ", surucu $($kart.Surucu)" } else { '' }
Yaz "GTA VI - larp: $($kart.Ad) $([math]::Round($kart.BellekMB / 1024, 1)) GB$surucuYazi -> $konsol$butceYazi, $Cozunurluk, $olcekYazi, kare uretimi $fgSecim, $Fps fps, dil $Dil" 'Cyan'
if ($Kuru) { Yaz ("larp " + ($arg -join ' ')); exit 0 }

# Eski gunlukler: son 10'u kalir.
$logKlasoru = Join-Path $kok 'logs'
Get-ChildItem -LiteralPath $logKlasoru -Filter '*.log' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending |
    Select-Object -Skip 10 | Remove-Item -Force -ErrorAction SilentlyContinue
$log = Join-Path $logKlasoru ('larp-{0}-{1}-{2}-fg{3}-{4:yyyyMMdd-HHmmss}.log' -f $konsol, $Dil, $Olcek, $fgSecim, (Get-Date))
Yaz "Gunluk: $log"
Yaz 'Ilk acilista ustteki derleme sayaci %100 olana kadar tuslar calismaz.'
Push-Location $kok
try {
    # larp bilgi satirlarini stderr'e yaziyor; PowerShell 5.1 bunlari hata saymasin.
    $ErrorActionPreference = 'Continue'
    & $Script:LarpExe @arg 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath $log
    Yaz "larp cikis kodu: $LASTEXITCODE"
    if ($LASTEXITCODE -eq -2005270523) { Yaz 'Ekran karti hatasi (0x887A0005): 1-KURULUM.bat ile nv-profile ayarini yap; Diger baslatmalar\TR-Series-S.bat ile dene.' 'Yellow' }
    elseif ($LASTEXITCODE -eq -1073740791) { Yaz 'Ekran karti bellegi yetmedi ya da yanlis kart: Diger baslatmalar\TR-Series-S.bat ile dene.' 'Yellow' }
} finally {
    Pop-Location
}
