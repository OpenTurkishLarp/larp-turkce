# GTA VI - larp baslatici penceresi (10 Aralik): F10 ayar menusunun aynisi oyun acilmadan once, artı oyun ve mod secimi.
# Ayarlar larp'in kendisinden gelir (larp launcher-info: F10'un sekmeleri, satirlari, Turkce adlari, su anki degerleri
# ve bu bilgisayar icin onerilenler) ve F10'un yazdigi dosyalara yazilir (larp launcher-set): ikisi hep ayni.
# Oyna: GTA6-Baslat.ps1 -Menuden ile (F10'un yonettigi ayarlar ortam degiskeniyle ezilmez).
# Modlar: bu klasordeki modlar\<ad>\mod.ini'den okunur; kurulu olmayan mod menude gorunmez.
# Yollar: baslatici_yollar.ini (bu klasorde ya da bir ustunde; bulundugu klasor kok olur) larp'i, oyunu, deneme
# kaydini, Oyna betigini ve Oyun sekmesinin satirlarini verir; yoksa paketin kendi klasorleri.
# Kullanim: GTA6-Baslatici.ps1            -> pencere
#           GTA6-Baslatici.ps1 -Resim a.png -Sekme 2   -> pencereyi gostermeden resmini cizer (sinama icin)
param(
    [string]$Resim = '',
    [int]$Sekme = 0,
    [int]$Satir = 0,
    [switch]$Gelismis,
    # Sinama: -Ayarla 'anahtar=deger', ... satirlari ayarlar (mod icin 'mod=<ad>'); -Kuru, Oyna'nin yaptigini yapar
    # (ayarlari yazar, son-baslatma.ps1'i hazirlar) ama oyunu acmaz.
    [string[]]$Ayarla = @(),
    [switch]$Kuru,
    # Sinama: -Resim ile, cizmeden once bu tuslara basilmis gibi (Down, Right, E, ...).
    [string[]]$Tuslar = @(),
    # Tanitim resmi: -Resim ile, bilgisayarin donanimi (kart, bellek, ekran) yazilmaz.
    [switch]$Vitrin,
    # -Resim'in buyutmesi (2: 2560x1520, keskin).
    [double]$ResimOlcek = 1
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

# ---------------------------------------------------------------- yollar ve baslaticinin kendi ayarlari

function Read-IniFile([string]$path) {
    $h = [ordered]@{}
    if (Test-Path $path) {
        foreach ($l in [IO.File]::ReadAllLines($path, [Text.Encoding]::UTF8)) {
            if ($l -match '^\s*([^;#\[][^=]*?)\s*=\s*(.*?)\s*$') { $h[$Matches[1]] = $Matches[2] }
        }
    }
    $h
}
function Save-IniFile([string]$path, $h) {
    $lines = @('; GTA VI baslatici secimleri (GTA6-Baslatici.ps1 yazar).')
    foreach ($k in $h.Keys) { $lines += ('{0} = {1}' -f $k, $h[$k]) }
    [IO.File]::WriteAllLines($path, $lines, [Text.UTF8Encoding]::new($false))
}

$kok = $PSScriptRoot
$yolDosyasi = @((Join-Path $PSScriptRoot 'baslatici_yollar.ini'), (Join-Path (Split-Path -Parent $PSScriptRoot) 'baslatici_yollar.ini')) |
    Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
$yollar = if ($yolDosyasi) { $kok = Split-Path -Parent $yolDosyasi; Read-IniFile $yolDosyasi } else { [ordered]@{} }
function Resolve-KokYolu([string]$yol) {
    if (-not $yol) { return '' }
    if ([IO.Path]::IsPathRooted($yol)) { return $yol }
    [IO.Path]::GetFullPath((Join-Path $kok $yol))
}
function Get-Yol([string]$anahtar, [string]$varsayilan) { if ($yollar.Contains($anahtar)) { Resolve-KokYolu $yollar[$anahtar] } else { $varsayilan } }
$anaLarp = Get-Yol 'larp' (Join-Path (Split-Path -Parent $PSScriptRoot) 'bin\larp.exe')
$denemeKoku = Get-Yol 'deneme' ''
$baslatBetigi = Get-Yol 'baslat' (Join-Path $PSScriptRoot 'Baslat.ps1')
$ilkAyarBetigi = Get-Yol 'ilk_ayar' ''
$surumYazisi = if ($yollar['surum']) { $yollar['surum'] } else { '' }
$oyunSatirlari = @((($(if ($yollar['oyun_satirlari']) { $yollar['oyun_satirlari'] } else { 'dil,pencere' })) -split ',') |
    ForEach-Object { $_.Trim() } | Where-Object { $_ })
if (-not $denemeKoku) { $oyunSatirlari = @($oyunSatirlari | Where-Object { $_ -ne 'kayit' }) }
# Oyun: yol, ya da kurulumun buldugu klasoru yazan dosya (oyun_klasoru_dosyasi, ilk satiri).
$oyun = ''
if ($yollar['oyun']) { $oyun = Resolve-KokYolu $yollar['oyun'] }
elseif ($yollar['oyun_klasoru_dosyasi']) {
    $oyun = ''
    $kayit = Resolve-KokYolu $yollar['oyun_klasoru_dosyasi']
    if (Test-Path -LiteralPath $kayit) {
        $klasor = ([IO.File]::ReadAllLines($kayit, [Text.Encoding]::UTF8) | Select-Object -First 1)
        if ($klasor) { $oyun = Join-Path $klasor.Trim() 'game_scarlett_master.exe' }
    }
}
if (-not $oyun -or -not (Test-Path -LiteralPath $oyun)) {
    $mesaj = if ($Resim -or $Kuru) { $null } else { 'Oyun klasörü bulunamadı. Önce 1-KURULUM.bat dosyasını çalıştır.' }
    if ($mesaj) { [void][Windows.MessageBox]::Show($mesaj, 'GTA VI', 'OK', 'Warning'); exit 1 }
    if (-not $oyun) { throw 'oyun klasoru kayitli degil' }
}
if (-not (Test-Path -LiteralPath $anaLarp)) {
    [void][Windows.MessageBox]::Show("larp.exe bulunamadı:`n$anaLarp", 'GTA VI', 'OK', 'Warning'); exit 1
}
$ayarDosyasi = Join-Path $kok 'baslatici.ini'
$secim = Read-IniFile $ayarDosyasi
foreach ($v in @(@('kayit', 'ana'), @('dil', 'tr'), @('derleme', 'atla'), @('pencere', 'gizli'), @('modlar', ''))) {
    if (-not $secim.Contains($v[0])) { $secim[$v[0]] = $v[1] }
}

function Get-Root { if ($secim['kayit'] -eq 'deneme') { $denemeKoku } else { $kok } }

# ---------------------------------------------------------------- larp ile konusma

function Invoke-Larp([string[]]$arguments, [string]$root) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $anaLarp
    $psi.Arguments = ($arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' '
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    $psi.StandardOutputEncoding = [Text.Encoding]::UTF8
    $psi.StandardErrorEncoding = [Text.Encoding]::UTF8
    $psi.EnvironmentVariables['LARP_DATA_DIR'] = (Join-Path $root 'data')
    $psi.EnvironmentVariables['LARP_CONTROLS_INI'] = (Join-Path $root 'controls.ini')
    foreach ($d in 'LARP_MOUSE_SENS', 'LARP_MOUSE_INVERT_Y', 'LARP_WHEEL_SCROLL_INVERT', 'LARP_VEHICLE_AUTO_CENTER', 'LARP_KEYBOARD_DRIVING') {
        [void]$psi.EnvironmentVariables.Remove($d)
    }
    $p = [Diagnostics.Process]::Start($psi)
    $out = $p.StandardOutput.ReadToEnd()
    $err = $p.StandardError.ReadToEnd()
    $p.WaitForExit()
    [pscustomobject]@{ Code = $p.ExitCode; Out = $out; Err = $err }
}

function Get-F10Info([string]$root) {
    $r = Invoke-Larp @('launcher-info', '--lang', 'tr', $oyun) $root
    $at = $r.Out.IndexOf('{"hardware"')
    if ($r.Code -ne 0 -or $at -lt 0) { throw "larp launcher-info calismadi: $($r.Err)" }
    $r.Out.Substring($at) | ConvertFrom-Json
}

# Eski bat'larin ortam degiskeniyle verdigi secimler F10'un dosyalarina bir kez yazilir (yoksa -Menuden ile
# klavyeyle surus kapanir, pencere moduna duser vb.).
function Initialize-Migration([string]$root) {
    $isaret = Join-Path $root 'data\baslatici_gecis.txt'
    if (Test-Path $isaret) { return }
    if ($ilkAyarBetigi) {
        # Paket: ilk acilista bu bilgisayarin kartina ve ekranina gore (Baslat.ps1 -IlkAyar yazar, isareti de o koyar).
        $p = Start-Process powershell -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$ilkAyarBetigi`"", '-IlkAyar') -WindowStyle Hidden -Wait -PassThru
        return
    }
    $controls = Join-Path $root 'controls.ini'
    if (Test-Path $controls) {
        $text = [IO.File]::ReadAllText($controls)
        if ($text -notmatch '(?m)^\s*keyboard_driving\s*=') {
            [IO.File]::AppendAllText($controls, "`r`n; Klavyeyle surus (eski baslaticinin LARP_KEYBOARD_DRIVING=1'i, 10 Aralik)`r`nkeyboard_driving = 1`r`n")
        }
    }
    $r = Invoke-Larp @('launcher-set', '--exe', $oyun, 'display_mode=borderless', 'vehicle_auto_center=auto',
        'resolution=2560x1440', 'frame_rate=60', 'upscaler=dlss', 'upscaler_mode=quality',
        'frame_generation=2x', 'frame_generator=dlss') $root
    if ($r.Code -eq 0) {
        New-Item -ItemType Directory -Force (Split-Path $isaret) | Out-Null
        [IO.File]::WriteAllText($isaret, "Eski bat secimleri F10 dosyalarina yazildi: $(Get-Date -Format s)`r`n$($r.Out)")
    }
}

# ---------------------------------------------------------------- modlar

function Get-Mods {
    $list = @()
    $dir = Join-Path $kok 'modlar'
    if (-not (Test-Path $dir)) { return $list }
    foreach ($d in Get-ChildItem $dir -Directory | Sort-Object Name) {
        $ini = Join-Path $d.FullName 'mod.ini'
        if (-not (Test-Path $ini)) { continue }
        $m = Read-IniFile $ini
        $list += [pscustomobject]@{
            Id = $d.Name; Dir = $d.FullName; Ad = $m['ad']; Aciklama = $m['aciklama']; Tur = $m['tur']; Tus = $m['tus']
            Cakisir = @(($m['cakisir'] -split ',') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
            Ortam = @(($m['ortam'] -split ',') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
            Kaynak = $m['kaynak']
        }
    }
    $list
}
$mods = @(Get-Mods)
function Get-ActiveMods { @(($secim['modlar'] -split ',') | ForEach-Object { $_.Trim() } | Where-Object { $_ -and ($mods.Id -contains $_) }) }

# exe_yani bir mod: larp.exe'nin bir kopyasi (bin) ve modun dosyalari yaninda; ana exe yenilenince kopya da yenilenir.
function Initialize-ExeMod($mod) {
    $bin = Join-Path $mod.Dir 'bin'
    $src = Split-Path $anaLarp
    New-Item -ItemType Directory -Force $bin | Out-Null
    $exe = Join-Path $bin 'larp.exe'
    $eski = -not (Test-Path $exe) -or ((Get-Item $exe).LastWriteTimeUtc -lt (Get-Item $anaLarp).LastWriteTimeUtc)
    if ($eski) {
        Copy-Item $anaLarp, (Join-Path $src 'winmm.dll') $bin -Force
        foreach ($f in 'tr_yama', 'D3D12') { Copy-Item (Join-Path $src $f) $bin -Recurse -Force }
    }
    Copy-Item (Join-Path $mod.Dir 'dosyalar\*') $bin -Recurse -Force
    $exe
}

# ---------------------------------------------------------------- satirlar

$whenText = @{ now = 'Hemen etkili olur.'; reset = 'Hemen etkili olur: görüntü yeniden kurulur.'; start = 'Bir sonraki başlatmada etkili olur.' }

function New-Row($key, $kind, $label, $about, $when, $values, $current, $rec, $why) {
    [pscustomobject]@{ Key = $key; Kind = $kind; Label = $label; About = $about; When = $when; Values = @($values)
        Current = $current; Rec = $rec; Why = $why; Original = $current }
}
function V($value, $name) { [pscustomobject]@{ value = $value; name = $name } }

function Build-Tabs {
    $root = Get-Root
    Initialize-Migration $root
    $script:info = Get-F10Info $root
    $tabs = New-Object System.Collections.ArrayList
    $tumOyunRows = @(
        (New-Row 'kayit' 'oyun' 'Kayıt' 'Oyunun hangi kayıt, önbellek ve tuş dosyasıyla açılacağı. Deneme kaydı ana kaydına dokunmaz (ayrı klasör).' 'start' @((V 'ana' 'Ana kayıt'), (V 'deneme' 'Deneme kaydı')) $secim['kayit'] $null $null),
        (New-Row 'dil' 'oyun' 'Oyun metni dili' 'Oyunun altyazı ve menü metinlerinin dili (Türkçe yama). Larp menülerinin dili Ekran sekmesindeki Dil satırıdır.' 'start' @((V 'tr' 'Türkçe'), (V 'en' 'İngilizce')) $secim['dil'] 'tr' $null),
        (New-Row 'pencere' 'oyun' 'Komut penceresi' 'Oyun açılırken larp''ın çıktısını gösteren pencere. Gizli: hiç açılmaz; oyun beklenmedik biçimde kapanırsa bir uyarı günlüğün yerini söyler. Her durumda her şey logs klasöründeki günlüğe yazılır.' 'start' @((V 'gizli' 'Gizli'), (V 'kucuk' 'Simge durumunda'), (V 'acik' 'Açık')) $secim['pencere'] 'gizli' 'Oyunun önünde fazladan bir pencere kalmaz; günlük yine yazılır.'),
        (New-Row 'derleme' 'oyun' 'Gölgelendirici beklemesi' 'Atla: ilk kez görülen bir nesnenin gölgelendiricisi hazır olana dek o nesne bir an geç görünür, oyun donmaz. Bekle: larp hazır olana kadar kareyi bekletir (kısa donmalar).' 'start' @((V 'atla' 'Atla'), (V 'bekle' 'Bekle')) $secim['derleme'] 'atla' 'İlk açılışlardaki 0,3-2,5 saniyelik donmaları önler (7 Aralık günlükleri).')
    )
    $oyunRows = @($tumOyunRows | Where-Object { $oyunSatirlari -contains $_.Key })
    [void]$tabs.Add([pscustomobject]@{ Name = 'Oyun'; Advanced = $false; Sections = @([pscustomobject]@{ Title = 'Başlatma'; Rows = $oyunRows }) })

    $active = Get-ActiveMods
    $modRows = @()
    foreach ($m in $mods) {
        $about = $m.Aciklama
        if ($m.Tus) { $about += "`n`nOyundaki tuşu: $($m.Tus)" }
        if ($m.Cakisir.Count) {
            $adlar = ($m.Cakisir | ForEach-Object { $c = $_; ($mods | Where-Object { $_.Id -eq $c }).Ad } | Where-Object { $_ }) -join ', '
            if ($adlar) { $about += "`nAynı anda açılamaz: $adlar" }
        }
        if ($m.Kaynak) { $about += "`nKaynak: $($m.Kaynak)" }
        $cur = if ($active -contains $m.Id) { 'on' } else { 'off' }
        $modRows += New-Row $m.Id 'mod' $m.Ad $about 'start' @((V 'off' 'Kapalı'), (V 'on' 'Açık')) $cur $null $null
    }
    if ($modRows.Count -eq 0) {
        $modRows += New-Row 'yok' 'bilgi' 'Kurulu mod yok' 'Modlar bu klasördeki modlar\<ad>\mod.ini ile tanınır.' 'start' @((V '' '-')) '' $null $null
    }
    [void]$tabs.Add([pscustomobject]@{ Name = 'Modlar'; Advanced = $false; Sections = @([pscustomobject]@{ Title = 'Oyun açılırken yüklenen modlar'; Rows = $modRows }) })

    foreach ($t in $script:info.tabs) {
        $sections = @()
        foreach ($s in $t.sections) {
            $rows = @()
            foreach ($r in $s.rows) {
                $recValue = $null; $why = $null
                if ($r.recommended) { $recValue = $r.recommended.value; $why = $r.recommended.why }
                $rows += New-Row $r.key $r.kind $r.label $r.about $r.when $r.values $r.current $recValue $why
            }
            $sections += [pscustomobject]@{ Title = $s.title; Rows = $rows }
        }
        [void]$tabs.Add([pscustomobject]@{ Name = $t.name; Advanced = [bool]$t.untested; Sections = $sections })
    }
    $tabs
}

# ---------------------------------------------------------------- gorunum

$brush = { param($hex) $b = New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString($hex)); $b.Freeze(); $b }
$Ivory = & $brush '#FBF3ED'; $Lilac = & $brush '#D5A2D4'; $Pink = & $brush '#FD74AF'; $Dim = & $brush '#B89CC0'
$Ink = & $brush '#240038'; $Sel = & $brush '#33FFFFFF'; $Panel = & $brush '#26000000'; $Clear = [Windows.Media.Brushes]::Transparent
$Head = New-Object Windows.Media.FontFamily 'Bahnschrift SemiBold Condensed'
$Body = New-Object Windows.Media.FontFamily 'Verdana'

function New-Text($text, $size, $fg, $family = $Body, $weight = 'Normal') {
    $t = New-Object Windows.Controls.TextBlock
    $t.Text = $text; $t.FontSize = $size; $t.Foreground = $fg; $t.FontFamily = $family
    $t.FontWeight = [Windows.FontWeights]::$weight
    $t.TextWrapping = 'Wrap'
    $t
}

function Get-ValueName($row, $value) {
    $v = $row.Values | Where-Object { $_.value -eq $value } | Select-Object -First 1
    $name = if ($v) { $v.name } else { $value }
    if ($row.Rec -and $value -eq $row.Rec) { $name += ' (önerilen)' }
    $name
}

$root = New-Object Windows.Controls.Grid
$root.Width = 1280; $root.Height = 760
$grad = New-Object Windows.Media.LinearGradientBrush
$grad.StartPoint = '0,0'; $grad.EndPoint = '1,1'
foreach ($g in @(@('#5A2E63', 0), @('#924D8A', 0.45), @('#5B2565', 0.75), @('#452456', 1))) {
    $grad.GradientStops.Add((New-Object Windows.Media.GradientStop ([Windows.Media.ColorConverter]::ConvertFromString($g[0])), $g[1]))
}
$root.Background = $grad
foreach ($h in 126, 52, '*', 64) {
    $rd = New-Object Windows.Controls.RowDefinition
    $rd.Height = if ($h -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { New-Object Windows.GridLength $h }
    $root.RowDefinitions.Add($rd)
}

# baslik: logo (gorsel\logo.png), yaninda AYARLAR ve bu bilgisayar
$logoYolu = Join-Path $kok 'gorsel\logo.png'
$headerRow = New-Object Windows.Controls.StackPanel
$headerRow.Orientation = 'Horizontal'
$headerRow.Margin = '40,14,48,0'
if (Test-Path $logoYolu) {
    $bi = New-Object Windows.Media.Imaging.BitmapImage
    $bi.BeginInit(); $bi.UriSource = [Uri]$logoYolu; $bi.CacheOption = 'OnLoad'; $bi.EndInit()
    $logo = New-Object Windows.Controls.Image
    $logo.Source = $bi; $logo.Height = 98; $logo.Margin = '0,0,18,0'
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($logo, 'HighQuality')
    $headerRow.Children.Add($logo) | Out-Null
}
$header = New-Object Windows.Controls.StackPanel
$header.VerticalAlignment = 'Center'
$title = New-Text 'AYARLAR' 46 $Ivory $Head 'Bold'
$header.Children.Add($title) | Out-Null
$sub = New-Text '' 13 $Lilac
$header.Children.Add($sub) | Out-Null
$headerRow.Children.Add($header) | Out-Null
[Windows.Controls.Grid]::SetRow($headerRow, 0); $root.Children.Add($headerRow) | Out-Null

# sekmeler
$tabBar = New-Object Windows.Controls.WrapPanel
$tabBar.Margin = '40,0,40,0'
[Windows.Controls.Grid]::SetRow($tabBar, 1); $root.Children.Add($tabBar) | Out-Null

# govde: satirlar | aciklama
$bodyGrid = New-Object Windows.Controls.Grid
$bodyGrid.Margin = '48,8,48,8'
foreach ($w in 7, 4) { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = New-Object Windows.GridLength $w, 'Star'; $bodyGrid.ColumnDefinitions.Add($cd) }
$scroll = New-Object Windows.Controls.ScrollViewer
$scroll.VerticalScrollBarVisibility = 'Hidden'
$rowsPanel = New-Object Windows.Controls.StackPanel
$scroll.Content = $rowsPanel
$bodyGrid.Children.Add($scroll) | Out-Null
$aboutBorder = New-Object Windows.Controls.Border
$aboutBorder.Background = $Panel; $aboutBorder.Margin = '28,0,0,0'; $aboutBorder.Padding = '22'; $aboutBorder.CornerRadius = 6
$aboutPanel = New-Object Windows.Controls.StackPanel
$aboutBorder.Child = $aboutPanel
[Windows.Controls.Grid]::SetColumn($aboutBorder, 1); $bodyGrid.Children.Add($aboutBorder) | Out-Null
[Windows.Controls.Grid]::SetRow($bodyGrid, 2); $root.Children.Add($bodyGrid) | Out-Null

# alt cubuk
$footer = New-Object Windows.Controls.Grid
$footer.Margin = '48,0,48,14'
foreach ($w in '*', 'Auto', 'Auto', 'Auto') {
    $cd = New-Object Windows.Controls.ColumnDefinition
    $cd.Width = if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }
    $footer.ColumnDefinitions.Add($cd)
}
$hints = New-Text '↑↓ satır   ←→ değer   Q / E sekme   Enter oyna   Esc çık' 13 $Dim
$hints.VerticalAlignment = 'Center'
$footer.Children.Add($hints) | Out-Null
function New-Button($text, $col, $primary) {
    $b = New-Object Windows.Controls.Button
    $b.Content = $text; $b.FontFamily = $Head; $b.FontSize = 20; $b.Padding = '22,6'; $b.Margin = '12,0,0,0'
    $b.Foreground = if ($primary) { $Ink } else { $Ivory }
    $b.Background = if ($primary) { $Pink } else { $Panel }
    $b.BorderThickness = 0; $b.Cursor = 'Hand'; $b.Focusable = $false
    [Windows.Controls.Grid]::SetColumn($b, $col); $footer.Children.Add($b) | Out-Null
    $b
}
$btnRec = New-Button 'ÖNERİLENLERİ UYGULA' 1 $false
$btnDefault = New-Button 'SEKMEYİ VARSAYILANA AL' 2 $false
$btnPlay = New-Button 'OYNA' 3 $true
[Windows.Controls.Grid]::SetRow($footer, 3); $root.Children.Add($footer) | Out-Null

# ---------------------------------------------------------------- durum ve cizim

$script:tabs = Build-Tabs
$script:tab = [Math]::Min([Math]::Max($Sekme, 0), $script:tabs.Count - 1)
$script:sel = $Satir
$script:showAdvanced = [bool]$Gelismis
$script:note = ''

function Get-VisibleTabs { @($script:tabs | Where-Object { -not $_.Advanced -or $script:showAdvanced }) }
function Get-TabRows { @((Get-VisibleTabs)[$script:tab].Sections | ForEach-Object { $_.Rows }) }

function Show-About {
    $aboutPanel.Children.Clear()
    $rows = Get-TabRows
    if ($rows.Count -eq 0) { return }
    $r = $rows[$script:sel]
    $aboutPanel.Children.Add((New-Text $r.Label.ToUpper() 26 $Ivory $Head 'Bold')) | Out-Null
    $v = New-Text (Get-ValueName $r $r.Current) 15 $Pink $Body 'Bold'
    $v.Margin = '0,6,0,12'; $aboutPanel.Children.Add($v) | Out-Null
    $a = New-Text $r.About 14 $Ivory
    $aboutPanel.Children.Add($a) | Out-Null
    if ($r.Kind -ne 'mod' -and $r.Kind -ne 'bilgi' -and $whenText[$r.When]) {
        $w = New-Text $whenText[$r.When] 13 $Lilac; $w.Margin = '0,12,0,0'; $aboutPanel.Children.Add($w) | Out-Null
    }
    if ($r.Rec) {
        $o = New-Text ('Önerilen: ' + (Get-ValueName $r $r.Rec).Replace(' (önerilen)', '')) 14 $Pink $Body 'Bold'
        $o.Margin = '0,16,0,4'; $aboutPanel.Children.Add($o) | Out-Null
        if ($r.Why) { $aboutPanel.Children.Add((New-Text $r.Why 13 $Ivory)) | Out-Null }
    }
    if ($script:note) {
        $n = New-Text $script:note 13 $Pink; $n.Margin = '0,16,0,0'; $aboutPanel.Children.Add($n) | Out-Null
    }
}

function Show-All {
    $script:selBorder = $null
    $vt = Get-VisibleTabs
    $surumEki = if ($surumYazisi) { ' ' + $surumYazisi } else { '' }
    $sub.Text = if ($Vitrin) { "GTA VI · larp$surumEki · Türkçe" }
        else { "GTA VI · larp$surumEki · " + $script:info.hardware + $(if ($oyunSatirlari -contains 'kayit') { '   ·   Kayıt: ' + $(if ($secim['kayit'] -eq 'deneme') { 'Deneme' } else { 'Ana' }) } else { '' }) }
    $tabBar.Children.Clear()
    for ($i = 0; $i -lt $vt.Count; $i++) {
        $tb = New-Text $vt[$i].Name.ToUpper() 19 $(if ($i -eq $script:tab) { $Ink } else { $Ivory }) $Head
        $tb.TextWrapping = 'NoWrap'
        $bd = New-Object Windows.Controls.Border
        $bd.Child = $tb; $bd.Padding = '12,5'; $bd.Margin = '0,0,6,6'; $bd.CornerRadius = 4; $bd.Cursor = 'Hand'
        $bd.Background = if ($i -eq $script:tab) { $Ivory } else { $Clear }
        $bd.Tag = $i
        $bd.Add_MouseLeftButtonUp({ param($s, $e) $script:tab = [int]$s.Tag; $script:sel = 0; $script:note = ''; Show-All })
        $tabBar.Children.Add($bd) | Out-Null
    }
    $adv = New-Text $(if ($script:showAdvanced) { 'GELİŞMİŞ: AÇIK' } else { 'GELİŞMİŞ: KAPALI' }) 15 $Dim $Head
    $adb = New-Object Windows.Controls.Border
    $adb.Child = $adv; $adb.Padding = '12,7'; $adb.Margin = '18,0,0,6'; $adb.Cursor = 'Hand'
    $adb.ToolTip = 'Oyunun etkisi bu bilgisayarda henüz bilinmeyen grafik ayarları (F10 deneme sekmeleri).'
    $adb.Add_MouseLeftButtonUp({ $script:showAdvanced = -not $script:showAdvanced; $script:tab = 0; $script:sel = 0; Show-All })
    $tabBar.Children.Add($adb) | Out-Null

    $rowsPanel.Children.Clear()
    $flat = 0
    foreach ($s in $vt[$script:tab].Sections) {
        $h = New-Text $s.Title.ToUpper() 15 $Pink $Head 'Bold'
        $h.Margin = '6,14,0,4'; $rowsPanel.Children.Add($h) | Out-Null
        foreach ($r in $s.Rows) {
            $g = New-Object Windows.Controls.Grid
            foreach ($w in 3, 2) { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = New-Object Windows.GridLength $w, 'Star'; $g.ColumnDefinitions.Add($cd) }
            $isSel = ($flat -eq $script:sel)
            $label = New-Text $r.Label 16 $(if ($isSel) { $Ink } else { $Ivory }) $Body
            $label.TextWrapping = 'NoWrap'; $label.TextTrimming = 'CharacterEllipsis'
            $vtxt = Get-ValueName $r $r.Current
            if ($r.Current -ne $r.Original) { $vtxt += '  •' }
            $val = New-Text ('‹  ' + $vtxt + '  ›') 16 $(if ($isSel) { $Ink } else { $(if ($r.Rec -and $r.Current -eq $r.Rec) { $Pink } else { $Ivory }) }) $Body $(if ($isSel) { 'Bold' } else { 'Normal' })
            $val.TextWrapping = 'NoWrap'; $val.TextAlignment = 'Right'; $val.TextTrimming = 'CharacterEllipsis'
            [Windows.Controls.Grid]::SetColumn($val, 1)
            $g.Children.Add($label) | Out-Null; $g.Children.Add($val) | Out-Null
            $bd = New-Object Windows.Controls.Border
            $bd.Child = $g; $bd.Padding = '12,7'; $bd.CornerRadius = 4; $bd.Cursor = 'Hand'
            $bd.Background = if ($isSel) { $Ivory } else { $Clear }
            $bd.Tag = $flat
            $bd.Add_MouseLeftButtonUp({ param($s, $e)
                    $i = [int]$s.Tag
                    if ($i -eq $script:sel) {
                        $x = $e.GetPosition($s).X
                        Step-Value $(if ($x -lt $s.ActualWidth * 0.62) { -1 } else { 1 })
                    } else { $script:sel = $i; $script:note = '' }
                    Show-All })
            $rowsPanel.Children.Add($bd) | Out-Null
            if ($isSel) { $script:selBorder = $bd }
            $flat++
        }
    }
    Show-About
    if ($script:selBorder) { $script:selBorder.BringIntoView() }
}

# ---------------------------------------------------------------- degistirme

function Set-ModValue($row, $value) {
    $active = [Collections.ArrayList]@(Get-ActiveMods)
    $script:note = ''
    if ($value -eq 'on') {
        $m = $mods | Where-Object { $_.Id -eq $row.Key }
        $off = @()
        foreach ($other in @($active)) {
            $o = $mods | Where-Object { $_.Id -eq $other }
            if (($m.Cakisir -contains $other) -or ($o.Cakisir -contains $m.Id)) { $active.Remove($other); $off += $o.Ad }
        }
        if (-not ($active -contains $row.Key)) { [void]$active.Add($row.Key) }
        if ($off.Count) { $script:note = 'Çakıştığı için kapatıldı: ' + ($off -join ', ') }
    } else { $active.Remove($row.Key) }
    $secim['modlar'] = ($active -join ',')
    foreach ($t in $script:tabs) { foreach ($s in $t.Sections) { foreach ($r in $s.Rows) { if ($r.Kind -eq 'mod') { $r.Current = $(if ($active -contains $r.Key) { 'on' } else { 'off' }) } } } }
}

function Set-RowValue($row, $value) {
    switch ($row.Kind) {
        'bilgi' { return }
        'mod' { Set-ModValue $row $value; return }
        'oyun' {
            $row.Current = $value
            $secim[$row.Key] = $value
            if ($row.Key -eq 'kayit') {
                # Baska kayit: onun F10 dosyalariyla yeniden okunur.
                [void](Save-PendingF10)
                $script:tabs = Build-Tabs
            }
            return
        }
        default { $row.Current = $value }
    }
}

function Step-Value([int]$dir) {
    $rows = Get-TabRows
    if ($rows.Count -eq 0) { return }
    $r = $rows[$script:sel]
    $vals = @($r.Values | ForEach-Object { $_.value })
    if ($vals.Count -lt 2) { return }
    $i = [Array]::IndexOf($vals, $r.Current)
    if ($i -lt 0) { $i = 0 }
    $i = ($i + $dir + $vals.Count) % $vals.Count
    Set-RowValue $r $vals[$i]
}

# Degisen F10 satirlari F10'un dosyalarina yazilir.
function Save-PendingF10 {
    $pairs = @()
    foreach ($t in $script:tabs) { foreach ($s in $t.Sections) { foreach ($r in $s.Rows) {
                if ($r.Kind -in 'setting', 'start', 'console' -and $r.Current -ne $r.Original) { $pairs += ('{0}={1}' -f $r.Key, $r.Current) }
            } } }
    if ($pairs.Count -eq 0) { return $true }
    $res = Invoke-Larp (@('launcher-set', '--exe', $oyun) + $pairs) (Get-Root)
    if ($res.Code -ne 0) {
        [Windows.MessageBox]::Show("Ayarlar yazılamadı:`n$($res.Err)`n$($res.Out)", 'GTA VI', 'OK', 'Warning') | Out-Null
        return $false
    }
    foreach ($t in $script:tabs) { foreach ($s in $t.Sections) { foreach ($r in $s.Rows) { $r.Original = $r.Current } } }
    $true
}

function Use-Recommended {
    $n = 0
    foreach ($t in $script:tabs) { foreach ($s in $t.Sections) { foreach ($r in $s.Rows) {
                if ($r.Rec -and $r.Current -ne $r.Rec) { Set-RowValue $r $r.Rec; $n++ }
            } } }
    $script:note = if ($n) { "$n satır önerilen değere alındı (Oyna'ya basınca yazılır)." } else { 'Bütün satırlar zaten önerilen değerde.' }
}

function Use-Defaults {
    foreach ($s in (Get-VisibleTabs)[$script:tab].Sections) { foreach ($r in $s.Rows) {
            if ($r.Kind -eq 'setting') { $r.Current = 'default' }
            elseif ($r.Kind -in 'start', 'console') { $r.Current = $r.Values[0].value }
        } }
    $script:note = 'Bu sekmenin satırları varsayılana alındı (Oyna''ya basınca yazılır).'
}

function Start-Game {
    if (-not (Save-PendingF10)) { return }
    Save-IniFile $ayarDosyasi $secim
    $args2 = @('-Menuden')
    if ($oyunSatirlari -contains 'dil') { $args2 += @('-Dil', $secim['dil']) }
    if ($oyunSatirlari -contains 'derleme') { $args2 += @('-Derleme', $secim['derleme']) }
    $acik = ($secim['pencere'] -eq 'acik')
    if (-not $acik) { $args2 += '-Sessiz' }
    if ($secim['kayit'] -eq 'deneme') { $args2 += @('-Kok', $denemeKoku) }
    $dirs = @(); $env2 = @(); $exe = ''
    foreach ($id in Get-ActiveMods) {
        $m = $mods | Where-Object { $_.Id -eq $id }
        if ($m.Tur -eq 'exe_yani') { $exe = Initialize-ExeMod $m } else { $dirs += $m.Dir }
        $env2 += $m.Ortam
    }
    $q = { param($s) "'" + ($s -replace "'", "''") + "'" }
    $line = "& " + (& $q $baslatBetigi) + ' ' + ($args2 -join ' ')
    if ($dirs.Count) { $line += ' -Modlar ' + (($dirs | ForEach-Object { & $q $_ }) -join ',') }
    if ($env2.Count) { $line += ' -ModOrtam ' + (($env2 | ForEach-Object { & $q $_ }) -join ',') }
    if ($exe) { $line += ' -LarpExe ' + (& $q $exe) }
    $script = @(
        '# GTA6-Baslatici.ps1 yazdi: son Oyna basisi.',
        '$Host.UI.RawUI.WindowTitle = ''GTA VI - larp''',
        $line
    )
    if ($acik) { $script += 'Write-Host ''''; Write-Host ''Oyun kapandi. Gunluk dosyalari logs klasorunde.''; Read-Host ''Kapatmak icin Enter''' }
    $son = Join-Path $kok 'son-baslatma.ps1'
    [IO.File]::WriteAllLines($son, $script, [Text.UTF8Encoding]::new($true))
    if ($Kuru) { Write-Output "kuru: $son"; return }
    $style = @{ gizli = 'Hidden'; kucuk = 'Minimized'; acik = 'Normal' }[$secim['pencere']]
    if (-not $style) { $style = 'Hidden' }
    Start-Process powershell -ArgumentList @('-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', "`"$son`"") -WorkingDirectory $kok -WindowStyle $style
    $window.Close()
}

function Find-Row([string]$key) {
    foreach ($t in $script:tabs) { foreach ($s in $t.Sections) { foreach ($r in $s.Rows) { if ($r.Key -eq $key) { return $r } } } }
}
foreach ($a in $Ayarla) {
    $k, $v = $a -split '=', 2
    if ($k -eq 'mod') { Set-ModValue (Find-Row $v) 'on'; continue }
    $r = Find-Row $k
    if (-not $r) { throw "boyle bir satir yok: $k" }
    Set-RowValue (Find-Row $k) $v
}
if ($Kuru) { Start-Game; return }

# Bir tusun isi: 'ciz' (yeniden ciz), 'bitti' (pencere kapandi/oyun acildi) ya da 'yok' (bu tus bizim degil).
function Invoke-Key([string]$key) {
    $rows = Get-TabRows
    $vtc = (Get-VisibleTabs).Count
    switch ($key) {
        'Up' { if ($script:sel -gt 0) { $script:sel-- }; $script:note = '' }
        'Down' { if ($script:sel -lt $rows.Count - 1) { $script:sel++ }; $script:note = '' }
        'Left' { Step-Value -1 }
        'Right' { Step-Value 1 }
        'Q' { $script:tab = ($script:tab - 1 + $vtc) % $vtc; $script:sel = 0; $script:note = '' }
        'E' { $script:tab = ($script:tab + 1) % $vtc; $script:sel = 0; $script:note = '' }
        'Return' { Start-Game; return 'bitti' }
        'Escape' { $window.Close(); return 'bitti' }
        default { return 'yok' }
    }
    'ciz'
}

# ---------------------------------------------------------------- resim (sinama) ya da pencere

foreach ($k in $Tuslar) { [void](Invoke-Key $k) }
Show-All
if ($Resim) {
    $root.Measure([Windows.Size]::new(1280, 760)); $root.Arrange([Windows.Rect]::new(0, 0, 1280, 760)); $root.UpdateLayout()
    $bmp = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int](1280 * $ResimOlcek)), ([int](760 * $ResimOlcek)), (96 * $ResimOlcek), (96 * $ResimOlcek), ([Windows.Media.PixelFormats]::Pbgra32)
    $bmp.Render($root)
    $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder
    $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
    $fs = [IO.File]::Create($Resim); $enc.Save($fs); $fs.Close()
    return
}

$window = New-Object Windows.Window
$window.Title = 'GTA VI'
$window.Content = $root
$window.SizeToContent = 'WidthAndHeight'
$window.ResizeMode = 'CanMinimize'
$window.WindowStartupLocation = 'CenterScreen'
$window.Background = $Ink
$simge = Join-Path $kok 'gorsel\logo.ico'
if (Test-Path $simge) { $window.Icon = [Windows.Media.Imaging.BitmapFrame]::Create([Uri]$simge) }
$btnPlay.Add_Click({ Start-Game })
$btnRec.Add_Click({ Use-Recommended; Show-All })
$btnDefault.Add_Click({ Use-Defaults; Show-All })
$window.Add_PreviewKeyDown({ param($s, $e)
        $r = Invoke-Key ([string]$e.Key)
        if ($r -ne 'yok') { $e.Handled = $true }
        if ($r -eq 'ciz') { Show-All } })
$window.Add_Closing({ Save-IniFile $ayarDosyasi $secim })
[void]$window.ShowDialog()
