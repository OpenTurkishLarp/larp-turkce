# GTA VI - larp Turkce paketi: kurulum.
#   1) oyun klasorunu bulur (game_scarlett_master.exe), surumun 1.0.2.1 oldugunu denetler
#   2) larp'in resmi paketinden DLSS / FSR / D3D12 calisma dosyalarini alir (onayla indirir, SHA-256 ile denetler)
#   3) data.rpf'deki buyuk baslik yazi tiplerine Turkce harfleri ekler (oyunun kendi dosyasindan uretir;
#      once yedek alir, sonucu ozetle dogrular)
#   4) RTX 20/30 kartlarda DLSS kare uretimi modunu kurar (onayla indirir, SHA-256 ile denetler)
#   5) Visual C++ calisma zamanini denetler (yoksa Microsoft'tan indirip kurmayi onerir)
#   6) NVIDIA golgelendirici bellegini (nv-profile) karta gore ayarlar (yonetici izni ister)
#   7) masaustune kisayol koyar
# Geri almak: 9-GERI-AL.bat (data.rpf'yi yedekten geri koyar, nv-profile ayarini kaldirir).
param(
    [string]$OyunKlasoru,
    [switch]$GeriAl,
    [switch]$OtomatikEvet,
    # Sinama icin adim atlama: indirme, mod, vc, nvprofil, kisayol
    [string[]]$Atla = @()
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Ortak.ps1')
. (Join-Path $PSScriptRoot 'YaziTipi.ps1')
$Atla = @($Atla | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim().ToLowerInvariant() } | Where-Object { $_ })
$sorun = 0
$bin = Join-Path $Script:Kok 'bin'

function Get-NvProfilMB {
    # larp bilgi satirlarini stderr'e yaziyor; PowerShell 5.1 'Stop' altinda bunu hata sayiyor.
    $ErrorActionPreference = 'Continue'
    $cikti = & $Script:LarpExe nv-profile 2>&1 | ForEach-Object { "$_" }
    $satir = $cikti | Where-Object { $_ -match '^larp\.exe:' } | Select-Object -First 1
    if ($satir -match 'shader heap (\d+) MiB') { return [int]$Matches[1] }
    return 0
}

Yaz ''
Yaz '=== GTA VI - larp Turkce paketi: kurulum ===' 'Cyan'
Yaz "Paket klasoru: $Script:Kok"
if (-not (Test-Path -LiteralPath $Script:LarpExe)) { Yaz "HATA: $Script:LarpExe yok. Paket eksik kopyalanmis." 'Red'; exit 1 }

# --- 1. Oyun klasoru ---
Yaz ''
Yaz '[1/7] Oyun klasoru' 'Cyan'
$oyun = $null
if ($OyunKlasoru) {
    if (Test-OyunKlasoru $OyunKlasoru) { $oyun = (Resolve-Path -LiteralPath $OyunKlasoru).Path }
    else { Yaz "Verilen klasorde game_scarlett_master.exe ve data.rpf yok: $OyunKlasoru" 'Red' }
}
if (-not $oyun) { $oyun = Get-KayitliOyunKlasoru }
if ($oyun) {
    Yaz "Oyun klasoru: $oyun"
} else {
    Yaz 'Oyun klasoru araniyor (birkac dakika surebilir)...'
    $adaylar = Find-OyunKlasorleri
    if ($adaylar.Count -gt 1) {
        Yaz "Birden fazla oyun klasoru bulundu; 1.0.2.1 olan seciliyor:"
        foreach ($a in $adaylar) { Yaz "  $a" }
        $uyan = @($adaylar | Where-Object { Test-OyunSurumu $_ })
        $oyun = if ($uyan.Count -gt 0) { $uyan[0] } else { $adaylar[0] }
    } elseif ($adaylar.Count -eq 1) {
        $oyun = $adaylar[0]
    }
    if (-not $oyun -and -not $OtomatikEvet) {
        Yaz 'Oyun klasoru bulunamadi. Acilan pencereden game_scarlett_master.exe dosyasinin oldugu klasoru sec.' 'Yellow'
        Add-Type -AssemblyName System.Windows.Forms
        $pencere = New-Object System.Windows.Forms.FolderBrowserDialog
        $pencere.Description = 'GTA VI oyun klasoru (game_scarlett_master.exe olan klasor)'
        if ($pencere.ShowDialog() -eq 'OK' -and (Test-OyunKlasoru $pencere.SelectedPath)) { $oyun = $pencere.SelectedPath }
    }
    if (-not $oyun) { Yaz 'HATA: oyun klasoru bulunamadi. 1-KURULUM.bat dosyasini tekrar calistir.' 'Red'; exit 1 }
    Yaz "Bulundu: $oyun" 'Green'
}
[IO.File]::WriteAllText($Script:OyunKlasoruDosyasi, $oyun, [Text.UTF8Encoding]::new($false))

if ($GeriAl) {
    Yaz ''
    Yaz '=== Geri alma ===' 'Cyan'
    $sonuc = Undo-YaziTipiYamasi $oyun
    switch ($sonuc) {
        'geri alindi' { Yaz 'data.rpf orijinaline dondu.' 'Green' }
        'zaten orijinal' { Yaz 'data.rpf zaten orijinal.' 'Green' }
        'yedek yok' { Yaz 'Yedek (data.rpf.orijinal) yok; data.rpf degistirilmemis olabilir.' 'Yellow' }
        default { Yaz 'data.rpf.orijinal beklenen orijinal degil; dokunulmadi.' 'Red' }
    }
    if ($Atla -notcontains 'nvprofil' -and (Get-NvProfilMB) -gt 0 -and
        (Read-Evet 'NVIDIA golgelendirici bellegi ayari da kaldirilsin mi?' $false -Otomatik:$OtomatikEvet)) {
        Start-Process -FilePath $Script:LarpExe -ArgumentList 'nv-profile', '--remove' -Verb RunAs -Wait -WindowStyle Hidden
        Yaz "nv-profile: $(if ((Get-NvProfilMB) -eq 0) { 'kaldirildi' } else { 'kaldirilamadi' })"
    }
    exit 0
}

# --- Surum ---
Yaz 'Oyun surumu denetleniyor...'
if (Test-OyunSurumu $oyun) {
    Yaz 'Surum 1.0.2.1: dogru.' 'Green'
} else {
    $sorun++
    Yaz 'UYARI: oyun 1.0.2.1 degil. Turkce metin, tuslar ve diger duzeltmeler bu pakette 1.0.2.1 icin;' 'Yellow'
    Yaz '        baska surumde kendilerini kapatirlar (oyun Ingilizce ve duzeltmesiz acilir).' 'Yellow'
    if (-not (Read-Evet 'Yine de devam edilsin mi?' $false -Otomatik:$OtomatikEvet)) { exit 1 }
}

# --- 2. larp'in resmi calisma dosyalari ---
Yaz ''
Yaz '[2/7] DLSS, FSR ve D3D12 calisma dosyalari (larp resmi paketi)' 'Cyan'
if (Test-LarpCalismaDosyalari) {
    Yaz 'Yerinde.' 'Green'
} elseif ($Atla -contains 'indirme') {
    Yaz 'Atlandi (sinama).' 'Yellow'
} else {
    Yaz 'Bu dosyalar NVIDIA, AMD ve Microsoft''a ait; pakete konmadi. larp''in kendi resmi paketinden alinacak:'
    Yaz "  $($Script:LarpPaketi.Url)"
    if (Read-Evet "larp resmi paketi ($([math]::Round($Script:LarpPaketi.Boy / 1MB)) MB) indirilip bu dosyalar alinsin mi?" $true -Otomatik:$OtomatikEvet) {
        try {
            $n = Install-LarpCalismaDosyalari
            Yaz "Alindi ($n dosya, SHA-256 dogrulandi)." 'Green'
        } catch {
            $sorun++
            Yaz "HATA: $_" 'Red'
            Yaz "Elle: paketi indir, icindeki Larp\bin\dlss, fsr ve D3D12 klasorlerini bu paketin bin klasorune kopyala." 'Yellow'
        }
    } else {
        $sorun++
        Yaz 'Bunlar olmadan DLSS, FSR ve oyun acilmaz. Elle: yukaridaki paketten bin\dlss, fsr, D3D12 klasorlerini kopyala.' 'Yellow'
    }
}

# --- 3. data.rpf yazi tipleri ---
Yaz ''
Yaz '[3/7] Turkce yazi tipleri (data.rpf)' 'Cyan'
Yaz 'data.rpf denetleniyor...'
try {
    $durum = Get-YaziTipiDurumu $oyun
    if ($durum -eq 'yamali') {
        Yaz 'Zaten yamali.' 'Green'
    } elseif ($durum -eq 'orijinal') {
        Yaz 'Yedek aliniyor (data.rpf.orijinal) ve yazi tipleri oyunun kendi dosyasindan uretiliyor (yarim dakika kadar)...'
        $null = Invoke-YaziTipiYamasi $oyun $PSScriptRoot
        Yaz 'Uygulandi ve dogrulandi.' 'Green'
    } else {
        $sorun++
        Yaz 'UYARI: data.rpf ne orijinal 1.0.2.1 ne de bu yamanin sonucu; dokunulmadi.' 'Yellow'
        Yaz '        Buyuk basliklarda g, s, i harfleri (Turkce) eksik gorunebilir; metinler yine Turkce.' 'Yellow'
    }
} catch {
    $sorun++
    Yaz "HATA: yazi tipleri uygulanamadi: $_" 'Red'
    Yaz '       data.rpf orijinal haliyle duruyor; metinler yine Turkce, yalniz buyuk basliklarda harf eksik olabilir.' 'Yellow'
}

# --- 4. RTX 20/30 kare uretimi modu ---
Yaz ''
Yaz '[4/7] RTX 20/30 icin DLSS kare uretimi modu' 'Cyan'
$kart = Get-EkranKarti
$oneri = Get-OnerilenAyar $kart
$modDll = Join-Path $bin 'mods\version.dll'
if ($oneri.FG -ne 'rtx2030') {
    Yaz 'Bu kart icin gerekmiyor.' 'Green'
} elseif (Test-Path -LiteralPath $modDll) {
    Yaz 'Kurulu.' 'Green'
} elseif ($Atla -contains 'mod') {
    Yaz 'Atlandi (sinama).' 'Yellow'
} else {
    Yaz 'Bu kartta DLSS kare uretimi yok; dlssg_for_sm86 modu onu calistirir (NVIDIA surucusu R580+ ister).'
    Yaz 'Mod NVIDIA dosyalari icerdigi icin pakete konmadi; yazarin kendi surum paketinden alinacak:'
    Yaz "  $($Script:ModPaketi.Url)"
    if (Read-Evet "Mod paketi ($([math]::Round($Script:ModPaketi.Boy / 1MB)) MB) indirilip kurulsun mu? (Kurulmazsa FSR kare uretimi kullanilir.)" $true -Otomatik:$OtomatikEvet) {
        try {
            $n = Install-KareUretimiModu
            Yaz "Kuruldu ($n dosya, SHA-256 dogrulandi)." 'Green'
        } catch {
            $sorun++
            Yaz "HATA: $_ (FSR kare uretimi kullanilacak)" 'Red'
        }
    } else {
        Yaz 'Kurulmadi; FSR kare uretimi kullanilacak.' 'Yellow'
    }
}

# --- 5. Visual C++ ---
Yaz ''
Yaz '[5/7] Microsoft Visual C++ calisma zamani' 'Cyan'
$vc = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' -ErrorAction SilentlyContinue
if ($vc -and $vc.Installed -eq 1 -and $vc.Major -eq 14 -and $vc.Minor -ge 44) {
    Yaz "Kurulu: $($vc.Version)" 'Green'
} elseif ($Atla -contains 'vc') {
    Yaz 'Atlandi (sinama).' 'Yellow'
} else {
    $eski = if ($vc) { " (kurulu: $($vc.Version), en az 14.44 gerekli)" } else { '' }
    Yaz "Visual C++ 2015-2022 x64 calisma zamani gerekli$eski." 'Yellow'
    if (Read-Evet "Microsoft'un sitesinden indirilip kurulsun mu?" $true -Otomatik:$OtomatikEvet) {
        $hedef = Join-Path $env:TEMP 'vc_redist.x64.exe'
        Yaz 'Indiriliyor: https://aka.ms/vs/17/release/vc_redist.x64.exe'
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $wc = New-Object Net.WebClient
        try { $wc.DownloadFile('https://aka.ms/vs/17/release/vc_redist.x64.exe', $hedef) } finally { $wc.Dispose() }
        $imza = Get-AuthenticodeSignature $hedef
        if ($imza.Status -ne 'Valid' -or $imza.SignerCertificate.Subject -notmatch 'Microsoft Corporation') {
            Yaz 'HATA: indirilen dosyanin Microsoft imzasi dogrulanamadi; kurulmadi.' 'Red'; $sorun++
        } else {
            Start-Process -FilePath $hedef -ArgumentList '/install', '/passive', '/norestart' -Verb RunAs -Wait
            Yaz 'Kuruldu.' 'Green'
        }
    } else { $sorun++; Yaz 'Kurulmadan oyun acilmaz: https://aka.ms/vs/17/release/vc_redist.x64.exe' 'Yellow' }
}

# --- 6. NVIDIA golgelendirici bellegi ---
Yaz ''
Yaz '[6/7] Ekran karti ve NVIDIA golgelendirici bellegi' 'Cyan'
Yaz "Ekran karti: $($kart.Ad), $([math]::Round($kart.BellekMB / 1024, 1)) GB"
$fgYazi = switch ($oneri.FG) { '2x' { 'DLSS 2x' } 'rtx2030' { 'DLSS 2x (mod) ya da FSR' } default { 'yok' } }
$butceYazi = if ($oneri.AkisButcesi) { ", akis butcesi $($oneri.AkisButcesi) MB" } else { '' }
Yaz "Otomatik ayar: $($oneri.Konsol)$butceYazi, kare uretimi $fgYazi"
if ($Atla -contains 'nvprofil') {
    Yaz 'Atlandi (sinama).' 'Yellow'
} elseif ($kart.Nvidia) {
    $simdi = Get-NvProfilMB
    if ($simdi -eq $oneri.ShaderHeapMB) {
        Yaz "Ayarli: $simdi MB." 'Green'
    } else {
        Yaz "Ayarlanacak: $($oneri.ShaderHeapMB) MB (simdi: $(if ($simdi) { "$simdi MB" } else { 'surucunun 512 MB varsayilani' })). Yonetici izni penceresi acilacak."
        try {
            Start-Process -FilePath $Script:LarpExe -ArgumentList 'nv-profile', '--mb', "$($oneri.ShaderHeapMB)" -Verb RunAs -Wait -WindowStyle Hidden
        } catch { Yaz "Yonetici izni verilmedi: $_" 'Yellow' }
        $simdi = Get-NvProfilMB
        if ($simdi -eq $oneri.ShaderHeapMB) { Yaz "Ayarlandi: $simdi MB." 'Green' }
        else { $sorun++; Yaz 'UYARI: ayarlanamadi. Bu olmadan oyun yukleme ekranindan sonra kapanabilir (0x887A0005). 1-KURULUM.bat ile tekrar dene.' 'Yellow' }
    }
} else {
    Yaz 'NVIDIA karti degil; bu adim atlandi.' 'Yellow'
}

# --- Windows ve bellek ---
$win = [Environment]::OSVersion.Version
if ($win.Build -lt 26100) { Yaz "Not: Windows surumu $($win.Build); 11 24H2 (26100) ve sonrasi daha hizli calisir." 'Yellow' }
$ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
if ($ram -lt 16) { $sorun++; Yaz "UYARI: $ram GB bellek; en az 16 GB gerekli." 'Yellow' }
elseif ($ram -lt 24) { Yaz "Not: $ram GB bellek; sanal bellek (pagefile) acik olmali (Windows varsayilani)." 'Yellow' }

# --- 7. Kisayol ---
Yaz ''
Yaz '[7/7] Masaustu kisayolu' 'Cyan'
$kisayol = Join-Path ([Environment]::GetFolderPath('Desktop')) 'GTA VI Turkce.lnk'
if ($Atla -contains 'kisayol') { Yaz 'Atlandi (sinama).' 'Yellow' }
elseif (Test-Path -LiteralPath $kisayol) { Yaz 'Var.' 'Green' }
elseif (Read-Evet 'Masaustune "GTA VI Turkce" kisayolu konsun mu?' $true -Otomatik:$OtomatikEvet) {
    $sh = New-Object -ComObject WScript.Shell
    $k = $sh.CreateShortcut($kisayol)
    $k.TargetPath = Join-Path $Script:Kok '2-OYNA-TURKCE.bat'
    $k.WorkingDirectory = $Script:Kok
    $k.IconLocation = "$Script:LarpExe,0"
    $k.Save()
    Yaz 'Kondu.' 'Green'
}

Yaz ''
if ($sorun -eq 0) { Yaz 'Kurulum tamam. Oynamak icin 2-OYNA-TURKCE.bat (ya da masaustu kisayolu).' 'Green' }
else { Yaz "Kurulum bitti, $sorun uyari var (yukarida sari/kirmizi). Oynamak icin 2-OYNA-TURKCE.bat." 'Yellow' }
Yaz 'Ilk acilista golgelendiriciler derlenir: ustteki sayac %100 olana kadar tuslar calismaz (birkac dakika).'
