# GTA VI - larp Turkce paketi: eski kurulumu bu yeni pakete gunceller.
# GUNCELLE.bat acar. Yeni paket eski klasorun DISINDA bir yere cikarilmis olmali.
#   -Eski <klasor>   eski kurulum; verilmezse masaustundeki "GTA VI Turkce" kisayolundan bulunur, yoksa sorulur
#   -OtomatikEvet    sorulari varsayilanla gecer
# Yapilanlar: oyun aciksa kapatilmasini bekler; larp surumu degistiyse cache silinir (golgelendirici cevirileri
# surume bagli); bin\shader-replace yenilenir; data (kayitlar), oyun-klasoru.txt ve kurulumun indirdigi dosyalar
# (bin\dlss, bin\fsr, bin\D3D12, bin\mods) yerinde kalir; controls.ini farkliysa yedeklenir; yeni dosyalar kopyalanir.
param(
    [string]$Eski,
    [switch]$OtomatikEvet,
    # Sinama icin: kisayol (masaustu kisayoluna dokunmaz), oyun (acik larp.exe denetimi; sinama klasorunde)
    [string[]]$Atla = @()
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Ortak.ps1')
$Atla = @($Atla | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim().ToLowerInvariant() } | Where-Object { $_ })
$yeni = $Script:Kok

Yaz 'GTA VI - larp Turkce paketi: guncelleme' 'Cyan'
Yaz "Yeni paket: $yeni"

function Test-PaketKlasoru([string]$Klasor) {
    $Klasor -and (Test-Path -LiteralPath (Join-Path $Klasor 'araclar\Ortak.ps1')) -and
        ((Test-Path -LiteralPath (Join-Path $Klasor '2-OYNA-TURKCE.bat')) -or (Test-Path -LiteralPath (Join-Path $Klasor '2-OYNA.bat')))
}
function Get-TamYol([string]$Klasor) { [IO.Path]::GetFullPath($Klasor).TrimEnd('\') }
# Paketin larp surumu (lisanslar\KAYNAK.txt; eski aile paketlerinde kaynak\KAYNAK.txt).
function Get-PaketSurumu([string]$Klasor) {
    foreach ($f in 'lisanslar\KAYNAK.txt', 'kaynak\KAYNAK.txt') {
        $yol = Join-Path $Klasor $f
        if ((Test-Path -LiteralPath $yol) -and ([IO.File]::ReadAllText($yol) -match 'v(\d+\.\d+\.\d+(?:-rc\.\d+)?)')) { return $Matches[1] }
    }
    'bilinmiyor'
}

# --- 1. Eski kurulum ---
if (-not $Eski) {
    $lnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'GTA VI Turkce.lnk'
    $aday = Get-KisayolKlasoru $lnk
    if ($aday -and (Test-PaketKlasoru $aday) -and ((Get-TamYol $aday) -ne (Get-TamYol $yeni))) { $Eski = $aday }
}
if (-not $Eski -and -not $OtomatikEvet) {
    Yaz 'Eski kurulum masaustu kisayolundan bulunamadi. Acilan pencereden eski GTA6-larp-TR klasorunu sec.' 'Yellow'
    Add-Type -AssemblyName System.Windows.Forms
    $pencere = New-Object System.Windows.Forms.FolderBrowserDialog
    $pencere.Description = 'Eski GTA6-larp-TR klasoru (icinde 1-KURULUM.bat olan)'
    if ($pencere.ShowDialog() -eq 'OK') { $Eski = $pencere.SelectedPath }
}
if (-not (Test-PaketKlasoru $Eski)) {
    Yaz 'HATA: eski kurulum bulunamadi. Daha once hic kurmadiysan bu dosya yerine 1-KURULUM.bat calistir.' 'Red'
    exit 1
}
$Eski = Get-TamYol $Eski
if ($Eski -eq (Get-TamYol $yeni)) {
    Yaz 'HATA: bu, eski kurulumun kendisi. Yeni paketi ayri bir klasore cikar (ornegin Indirilenler) ve bu dosyayi oradan calistir.' 'Red'
    exit 1
}
Yaz "Eski kurulum: $Eski" 'Green'

# --- 2. Oyun kapali olmali ---
while ($Atla -notcontains 'oyun' -and (Get-Process -Name larp -ErrorAction SilentlyContinue)) {
    Yaz 'Oyun acik. Once oyunu kapat (gerekirse Gorev Yoneticisi''nden larp.exe), sonra Enter''a bas.' 'Yellow'
    if ($OtomatikEvet) { Yaz 'HATA: oyun acik.' 'Red'; exit 1 }
    [void](Read-Host)
}

# --- 3. Surumler ---
$eskiSurum = Get-PaketSurumu $Eski
$yeniSurum = Get-PaketSurumu $yeni
# Golgelendirici cevirileri larp surumune bagli: surum degistiyse eski cache ise yaramaz.
$cacheSil = $eskiSurum -ne $yeniSurum
Yaz ("larp surumu: {0} -> {1}: {2}" -f $eskiSurum, $yeniSurum, $(if ($cacheSil) { 'cache de yenilenecek (ilk acilista golgelendiriciler yeniden derlenir)' } else { 'cache kalir' }))
if (-not (Read-Evet 'Guncelleme baslasin mi? (data klasorundeki kayitlara dokunulmaz)' $true -Otomatik:$OtomatikEvet)) {
    Yaz 'Vazgecildi.'
    exit 0
}

# --- 4. controls.ini yedegi ---
$eskiControls = Join-Path $Eski 'controls.ini'
$yeniControls = Join-Path $yeni 'controls.ini'
if ((Test-Path -LiteralPath $eskiControls) -and (Test-Path -LiteralPath $yeniControls) -and
    ((Get-FileHash -LiteralPath $eskiControls).Hash -ne (Get-FileHash -LiteralPath $yeniControls).Hash)) {
    $yedek = Join-Path $Eski ('controls.ini.yedek-{0:yyyyMMdd-HHmmss}' -f (Get-Date))
    Copy-Item -LiteralPath $eskiControls -Destination $yedek
    Yaz "controls.ini farkliydi: eskisi $yedek olarak saklandi (yenisi yerine geciyor)." 'Yellow'
}

# --- 5. Eskiyen dosyalari sil (kurulumun indirdikleri kalir) ---
$sil = @('bin\shader-replace') + $(if ($cacheSil) { @('cache') } else { @() })
foreach ($ad in $sil) {
    $yol = Join-Path $Eski $ad
    if (Test-Path -LiteralPath $yol) {
        Yaz "Siliniyor: $yol"
        Remove-Item -LiteralPath $yol -Recurse -Force
    }
}

# --- 6. Yeni dosyalari kopyala (data, logs, cache, indirilen, oyun-klasoru.txt haric) ---
Yaz 'Yeni dosyalar kopyalaniyor...'
$robo = @($yeni, $Eski, '/E', '/R:1', '/W:1', '/NFL', '/NDL', '/NJH', '/NJS', '/NP',
    '/XD', (Join-Path $yeni 'data'), (Join-Path $yeni 'logs'), (Join-Path $yeni 'cache'), (Join-Path $yeni 'indirilen'),
    '/XF', 'oyun-klasoru.txt')
& robocopy @robo | Out-Null
if ($LASTEXITCODE -ge 8) { Yaz "HATA: kopyalama basarisiz (robocopy $LASTEXITCODE). Yeni paketi elle eski klasorun ustune kopyala." 'Red'; exit 1 }

# --- 7. Eski oyna dosyalari ve kisayol ---
foreach ($ad in '2-OYNA-TURKCE.bat', '3-OYNA-INGILIZCE.bat') {
    $yol = Join-Path $Eski $ad
    if (Test-Path -LiteralPath $yol) { Remove-Item -LiteralPath $yol -Force }
}
if ($Atla -contains 'kisayol') {
    Yaz 'Masaustu kisayolu: atlandi (sinama).' 'Yellow'
} else {
    $lnk = Set-MasaustuKisayolu $Eski
    Yaz "Masaustu kisayolu: $lnk (ayarlar penceresi, OYNA)" 'Green'
}

# --- 8. Kurulumun indirdikleri yerinde mi ---
$eksik = @()
foreach ($f in 'bin\dlss\nvngx_dlss.dll', 'bin\D3D12\D3D12Core.dll') {
    if (-not (Test-Path -LiteralPath (Join-Path $Eski $f))) { $eksik += $f }
}
$k = Get-EkranKarti
if ($k.RtxNesli -ge 20 -and $k.RtxNesli -lt 40 -and -not (Test-Path -LiteralPath (Join-Path $Eski 'bin\mods\version.dll'))) {
    $eksik += 'bin\mods (RTX 20/30 kare uretimi modu)'
}
Yaz ''
if ($eksik.Count) {
    Yaz ("Eksik: {0}. Guncellenen klasordeki 1-KURULUM.bat'i calistir; eksikleri sorarak indirir." -f ($eksik -join ', ')) 'Yellow'
}
Yaz 'Guncelleme tamam. Masaustundeki "GTA VI Turkce" ya da 2-OYNA.bat ile ac: once ayarlar penceresi gelir, OYNA ile oyun acilir.' 'Green'
if ($cacheSil) { Yaz 'Ilk acilista golgelendiriciler derlenir, uzun surebilir: oyunu acilis ekraninda bekle, kapatma.' }
