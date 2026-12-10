# GTA VI - larp Turkce paketi: kurulum ve baslatici icin ortak islevler.
# (Kurulum.ps1 ve Baslat.ps1 bunu yukler; tek basina calistirilmaz.)

$Script:Kok = Split-Path -Parent $PSScriptRoot
$Script:LarpExe = Join-Path $Script:Kok 'bin\larp.exe'
$Script:OyunKlasoruDosyasi = Join-Path $Script:Kok 'oyun-klasoru.txt'
# Oyunun 1.0.2.1 surumu (bu paketteki her duzeltme bu surume gore).
$Script:ExeSha = 'E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993'
$Script:ExeBoy = 120181760
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }

# Pakette olmayan, kurulumun onayla resmi yerlerinden indirdigi dosyalar. Her biri sabit bir surum; inen dosya
# boyu ve SHA-256 ozeti tutmazsa kullanilmaz.
# larp'in kendi resmi paketi: NVIDIA DLSS, AMD FSR ve Microsoft D3D12 (Agility) calisma dosyalari bunun icinden alinir.
$Script:LarpPaketi = @{
    Ad   = 'larp-v1.3.1-rc.4-windows-FULL.zip'
    Url  = 'https://github.com/larpcity/larp/releases/download/v1.3.1-rc.4/larp-v1.3.1-rc.4-windows-FULL.zip'
    Sha  = '472225C05981AB0F7782ABB4A5A41BF082A5A736B6D083BEBC2F249C25059C6B'
    Boy  = 133214404
}
# RTX 20/30 icin DLSS kare uretimi modu (github.com/sdli1995/dlssg_for_sm86): yazarin kendi surum paketi.
$Script:ModPaketi = @{
    Ad   = 'dlssg-release-0.4.3-bugfix2-x64.zip'
    Url  = 'https://github.com/sdli1995/dlssg_for_sm86/releases/download/0.4.3-bugfix2/dlssg-release-0.4.3-bugfix2-x64.zip'
    Sha  = '032735C063D372D52961CA4583D449FA2F800BE74D5D6373DA3EE9B574BC0860'
    Boy  = 145644848
}

function Yaz([string]$Metin, [string]$Renk = 'Gray') { Write-Host $Metin -ForegroundColor $Renk }

function Get-Ozet([string]$Yol) {
    (Get-FileHash -LiteralPath $Yol -Algorithm SHA256).Hash
}

# Oyun klasoru dogru mu: game_scarlett_master.exe ve data.rpf var mi.
function Test-OyunKlasoru([string]$Klasor) {
    return $Klasor -and (Test-Path -LiteralPath (Join-Path $Klasor 'game_scarlett_master.exe')) -and
        (Test-Path -LiteralPath (Join-Path $Klasor 'data.rpf'))
}

function Get-KayitliOyunKlasoru {
    if (Test-Path -LiteralPath $Script:OyunKlasoruDosyasi) {
        $k = (Get-Content -LiteralPath $Script:OyunKlasoruDosyasi -Encoding UTF8 -TotalCount 1).Trim()
        if (Test-OyunKlasoru $k) { return $k }
    }
    return $null
}

function Test-OyunSurumu([string]$Klasor) {
    $exe = Join-Path $Klasor 'game_scarlett_master.exe'
    if ((Get-Item -LiteralPath $exe).Length -ne $Script:ExeBoy) { return $false }
    return (Get-Ozet $exe) -eq $Script:ExeSha
}

# Surucularda game_scarlett_master.exe arar (Windows ve sistem klasorleri atlanir).
function Find-OyunKlasorleri([int]$Derinlik = 5) {
    $bulunan = New-Object System.Collections.Generic.List[string]
    $atla = @('Windows', '$Recycle.Bin', 'System Volume Information', 'ProgramData', 'AppData', 'Recovery',
        'PerfLogs', 'node_modules', '.git', 'WindowsApps', 'Config.Msi', 'MSOCache')
    # Once paketin yani ve ustu (cogu kisi oyunu ve paketi ayni yere koyar).
    $ilk = @((Split-Path -Parent $Script:Kok))
    foreach ($a in $ilk) {
        if (Test-OyunKlasoru $a) { $bulunan.Add($a) }  # paket oyun klasorunun icine konmus
        foreach ($d in @(Get-ChildItem -LiteralPath $a -Directory -ErrorAction SilentlyContinue)) {
            if (Test-OyunKlasoru $d.FullName) { $bulunan.Add($d.FullName) }
        }
    }
    if ($bulunan.Count -gt 0) { return ,$bulunan.ToArray() }
    $suruculer = [IO.DriveInfo]::GetDrives() | Where-Object { $_.IsReady -and $_.DriveType -eq 'Fixed' }
    foreach ($s in $suruculer) {
        Yaz "  $($s.Name) taraniyor..."
        $kuyruk = New-Object System.Collections.Generic.Queue[object]
        $kuyruk.Enqueue(@($s.RootDirectory.FullName, 0))
        while ($kuyruk.Count -gt 0) {
            $is = $kuyruk.Dequeue()
            $yol = $is[0]; $d = $is[1]
            if (Test-Path -LiteralPath (Join-Path $yol 'game_scarlett_master.exe')) {
                if (Test-OyunKlasoru $yol) { $bulunan.Add($yol) }
                continue
            }
            if ($d -ge $Derinlik) { continue }
            try { $alt = [IO.Directory]::EnumerateDirectories($yol) } catch { continue }
            try {
                foreach ($a in $alt) {
                    $ad = [IO.Path]::GetFileName($a)
                    if ($atla -contains $ad) { continue }
                    $kuyruk.Enqueue(@($a, ($d + 1)))
                }
            } catch { }
        }
    }
    return ,$bulunan.ToArray()
}

# Ekran karti: ad ve kendi bellegi (MB). Once nvidia-smi, sonra surucu kaydi.
function Get-EkranKarti {
    $ad = $null; $mb = 0; $surucu = 0.0
    $smi = Get-Command nvidia-smi -ErrorAction SilentlyContinue
    if ($smi) {
        try {
            $satir = & $smi.Source --query-gpu=name,memory.total,driver_version --format=csv,noheader,nounits 2>$null | Select-Object -First 1
            if ($satir -match '^(.+?),\s*(\d+)\s*,\s*([\d.]+)') {
                $ad = $Matches[1].Trim(); $mb = [int]$Matches[2]
                $surucu = [double]::Parse(($Matches[3] -replace '^(\d+\.\d+).*', '$1'), [Globalization.CultureInfo]::InvariantCulture)
            }
        } catch { }
    }
    if (-not $ad) {
        $sinif = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
        foreach ($k in @(Get-ChildItem $sinif -ErrorAction SilentlyContinue)) {
            $p = Get-ItemProperty $k.PSPath -ErrorAction SilentlyContinue
            if (-not $p -or -not $p.DriverDesc) { continue }
            $bellek = 0
            if ($p.'HardwareInformation.qwMemorySize') { $bellek = [long]$p.'HardwareInformation.qwMemorySize' }
            elseif ($p.'HardwareInformation.MemorySize' -is [int] -or $p.'HardwareInformation.MemorySize' -is [long]) { $bellek = [long]$p.'HardwareInformation.MemorySize' }
            $m = [int]($bellek / 1MB)
            if ($m -gt $mb) { $mb = $m; $ad = $p.DriverDesc }
        }
    }
    $nesil = 0
    if ($ad -match 'RTX\s*(\d{2})\d{2}') { $nesil = [int]$Matches[1] }
    [pscustomobject]@{ Ad = $ad; BellekMB = $mb; Nvidia = ($ad -match 'NVIDIA|GeForce|RTX|GTX'); RtxNesli = $nesil; Surucu = $surucu }
}

# Bu karta onerilen ayarlar (larp kurulum rehberine gore: 16 GB+ Series X; 12 GB Series X + akis butcesi 3000
# ya da Series S; 6-10 GB Series S + 2500). Kare uretimi: RTX 40/50 DLSS'in kendisi;
# RTX 20/30 DLSS kare uretimi modu (bin\mods, dlssg_for_sm86; NVIDIA surucusu R580+), olmazsa AMD FSR.
function Get-OnerilenAyar($Kart) {
    $mb = $Kart.BellekMB
    if ($mb -ge 15000) { $konsol = 'series-x'; $butce = 0; $heap = 2048 }
    elseif ($mb -ge 11000) { $konsol = 'series-x'; $butce = 3000; $heap = 2048 }
    # 6 GB (RTX 2060) da 2500: 1500 MB'ta yeni oyunun ilk sahnesi yuklenemiyor (butce doluyor, siyah ekran).
    else { $konsol = 'series-s'; $butce = 2500; $heap = 1024 }
    $fg = if ($Kart.RtxNesli -ge 40) { '2x' } elseif ($Kart.RtxNesli -ge 20) { 'rtx2030' } else { 'off' }
    [pscustomobject]@{ Konsol = $konsol; AkisButcesi = $butce; ShaderHeapMB = $heap; FG = $fg }
}

# Ekranin gercek cozunurlugu (Windows olceklemesinden bagimsiz): en buyuk etkin goruntu.
function Get-EkranBoyu {
    $w = 0; $h = 0
    foreach ($v in @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue)) {
        if ($v.CurrentVerticalResolution -gt $h) { $h = [int]$v.CurrentVerticalResolution; $w = [int]$v.CurrentHorizontalResolution }
    }
    [pscustomobject]@{ Genislik = $w; Yukseklik = $h }
}

# Masaustu kisayolu "GTA VI Turkce": baslatici penceresi (araclar\Baslatici.ps1), logo simgesiyle, komut penceresi
# acilmadan. Calisma klasoru paketin kendisi (guncelleme eski kurulumu buradan bulur).
function Set-MasaustuKisayolu([string]$PaketKoku) {
    $kisayol = Join-Path ([Environment]::GetFolderPath('Desktop')) 'GTA VI Turkce.lnk'
    $sh = New-Object -ComObject WScript.Shell
    $k = $sh.CreateShortcut($kisayol)
    $k.TargetPath = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $k.Arguments = '-NoProfile -STA -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + (Join-Path $PaketKoku 'araclar\Baslatici.ps1') + '"'
    $k.WorkingDirectory = $PaketKoku
    $k.WindowStyle = 7
    $simge = Join-Path $PaketKoku 'gorsel\logo.ico'
    $k.IconLocation = if (Test-Path -LiteralPath $simge) { "$simge,0" } else { (Join-Path $PaketKoku 'bin\larp.exe') + ',0' }
    $k.Save()
    $kisayol
}

# Paketin kisayolundan kurulum klasoru (eski kisayol 2-OYNA-TURKCE.bat'i, yenisi powershell'i acar).
function Get-KisayolKlasoru([string]$Lnk) {
    if (-not (Test-Path -LiteralPath $Lnk)) { return $null }
    $k = (New-Object -ComObject WScript.Shell).CreateShortcut($Lnk)
    if ($k.TargetPath -match '\.bat$') { return (Split-Path -Parent $k.TargetPath) }
    if ($k.WorkingDirectory) { return $k.WorkingDirectory }
    $null
}

function Read-Evet([string]$Soru, [bool]$Varsayilan = $true, [switch]$Otomatik) {
    if ($Otomatik) { Yaz "$Soru -> $(if ($Varsayilan) { 'E' } else { 'H' }) (otomatik)"; return $Varsayilan }
    $ek = if ($Varsayilan) { '[E/h]' } else { '[e/H]' }
    $c = Read-Host "$Soru $ek"
    if ([string]::IsNullOrWhiteSpace($c)) { return $Varsayilan }
    return $c.Trim().ToLowerInvariant().StartsWith('e')
}

# Resmi yerinden indirir; paketin 'indirilen' klasorunde dogru dosya zaten varsa yeniden indirmez.
# Boy ya da SHA-256 tutmazsa inen dosya silinir ve hata verilir. Dondurdugu: dosyanin yolu.
function Get-DogrulanmisIndirme($Paket) {
    $klasor = Join-Path $Script:Kok 'indirilen'
    New-Item -ItemType Directory -Force $klasor | Out-Null
    $hedef = Join-Path $klasor $Paket.Ad
    if ((Test-Path -LiteralPath $hedef) -and (Get-Item -LiteralPath $hedef).Length -eq $Paket.Boy -and
        (Get-Ozet $hedef) -eq $Paket.Sha) { return $hedef }
    $gecici = "$hedef.indiriliyor"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Yaz "Indiriliyor ($([math]::Round($Paket.Boy / 1MB)) MB): $($Paket.Url)"
    $wc = New-Object Net.WebClient
    try { $wc.DownloadFile($Paket.Url, $gecici) } finally { $wc.Dispose() }
    if ((Get-Item -LiteralPath $gecici).Length -ne $Paket.Boy -or (Get-Ozet $gecici) -ne $Paket.Sha) {
        Remove-Item -LiteralPath $gecici -Force
        throw "indirilen dosya beklenen surum degil (boy ya da SHA-256 tutmadi): $($Paket.Ad)"
    }
    Move-Item -LiteralPath $gecici -Destination $hedef -Force
    return $hedef
}

# Zip'ten kurallara uyan dosyalari acar. $Kurallar: @(@('desen', 'hedef klasor'), ...); desenin 1. grubu,
# dosyanin hedef klasorun altindaki yolu ('/' ile). Ilk uyan kural gecerli. Dondurdugu: acilan dosya sayisi.
function Expand-ZipSecili([string]$Zip, [object[]]$Kurallar) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $z = [IO.Compression.ZipFile]::OpenRead($Zip)
    $n = 0
    try {
        foreach ($e in $z.Entries) {
            if ($e.FullName.EndsWith('/')) { continue }
            foreach ($k in $Kurallar) {
                $m = [regex]::Match($e.FullName, $k[0])
                if (-not $m.Success) { continue }
                $goreli = $m.Groups[1].Value -replace '/', '\'
                if ($goreli -match '(^|\\)\.\.(\\|$)' -or [IO.Path]::IsPathRooted($goreli)) { throw "zip'te gecersiz yol: $($e.FullName)" }
                $hedef = Join-Path $k[1] $goreli
                New-Item -ItemType Directory -Force (Split-Path -Parent $hedef) | Out-Null
                [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $hedef, $true)
                $n++
                break
            }
        }
    } finally { $z.Dispose() }
    return $n
}

# larp'in resmi paketinden gelen calisma dosyalari yerinde mi (DLSS, FSR, D3D12).
function Test-LarpCalismaDosyalari {
    $bin = Join-Path $Script:Kok 'bin'
    return (Test-Path -LiteralPath (Join-Path $bin 'dlss\nvngx_dlss.dll')) -and
        (Test-Path -LiteralPath (Join-Path $bin 'D3D12\D3D12Core.dll')) -and
        (@(Get-ChildItem -LiteralPath (Join-Path $bin 'fsr') -Filter '*.dll' -ErrorAction SilentlyContinue).Count -gt 0)
}

# larp'in resmi paketini indirir (ya da indirilmis olani kullanir), icinden yalniz bin\dlss, bin\fsr ve
# bin\D3D12 klasorlerini bu paketin bin klasorune acar. Dondurdugu: acilan dosya sayisi.
function Install-LarpCalismaDosyalari {
    $zip = Get-DogrulanmisIndirme $Script:LarpPaketi
    $n = Expand-ZipSecili $zip @(, @('(?i)^(?:[^/]+/)?bin/((?:dlss|fsr|D3D12)/.+)$', (Join-Path $Script:Kok 'bin')))
    if (-not (Test-LarpCalismaDosyalari)) { throw "paketten beklenen dosyalar cikmadi ($n dosya)" }
    Remove-Item -LiteralPath $zip -Force
    return $n
}

# RTX 20/30 kare uretimi modunu (dlssg_for_sm86) yazarin paketinden bin\mods'a kurar: version.dll,
# dlssg_sm86.ini, dlssg_sm86\backend|kernels|runtime ve modun lisans/belge dosyalari. Dondurdugu: dosya sayisi.
function Install-KareUretimiModu {
    $zip = Get-DogrulanmisIndirme $Script:ModPaketi
    $mods = Join-Path $Script:Kok 'bin\mods'
    $n = Expand-ZipSecili $zip @(
        @('(?i)^(version\.dll|dlssg_sm86\.ini)$', $mods),
        @('(?i)^(dlssg_sm86/(?:backend|kernels|runtime)/.+)$', $mods),
        @('(?i)^(LICENSE\.md|THIRD_PARTY_NOTICES\.txt|README\.md|README\.en\.md)$', (Join-Path $mods 'dlssg_sm86-belgeler')))
    if (-not (Test-Path -LiteralPath (Join-Path $mods 'version.dll'))) { throw "paketten beklenen dosyalar cikmadi ($n dosya)" }
    Remove-Item -LiteralPath $zip -Force
    return $n
}
