# Mod veritabanini (data/moddb.json) ve trade stat listesini (data/trade_stats.json) yeniden uretir.
#  - Mod verisi: RePoE fork (poe2), sabit bir commit'ten indirilir.
#  - Trade stat listesi: resmi trade sitesinin herkese acik stat listesi (tek istek).
# Kullanim:  pwsh tools/update-moddb.ps1 [-Commit <sha>] [-Version <surum>]
# Yeni yama ciktiginda https://github.com/repoe-fork/poe2/commits adresinden "Export x.y.z" commit'ini secin.
# Not: RePoE 1.0.0.4 stat_translations dosyasi bos gelir; bu arac onu kullanmaz (mods.json'daki metni kullanir).
param(
    # full id: raw.githubusercontent.com doesn't resolve a short one
    [string]$Commit = '70f3cab9de23ffec9f1f514741074f02380405ab',
    [string]$Version = '1.0.0.4'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$work = Join-Path ([IO.Path]::GetTempPath()) "repoe-$Commit"
New-Item -ItemType Directory -Force $work | Out-Null
$ua = 'poe-companion-moddb-gen (+https://github.com/)'

# newer exports ship only the plain .json files; older ones the .min.json ones
foreach ($n in 'mods', 'mods_by_base', 'base_items') {
    if ((Test-Path (Join-Path $work "$n.min.json")) -or (Test-Path (Join-Path $work "$n.json"))) { continue }
    $ok = $false
    foreach ($f in "$n.min.json", "$n.json") {
        $url = "https://raw.githubusercontent.com/repoe-fork/poe2/$Commit/data/$f"
        try {
            Write-Host "indiriliyor: $url"
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile (Join-Path $work $f) -UserAgent $ua
            $ok = $true
            break
        } catch {
            Write-Host "yok: $f"
        }
    }
    if (-not $ok) { throw "$n indirilemedi" }
}

$stats = Join-Path $work 'trade-stats.json'
if (-not (Test-Path $stats)) {
    Write-Host 'indiriliyor: trade stat listesi'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://www.pathofexile.com/api/trade2/data/stats' -OutFile $stats -UserAgent $ua
}

cargo run --release --manifest-path (Join-Path $root 'tools/moddb-gen/Cargo.toml') -- `
    $work (Join-Path $root 'data/moddb.json') $Version $stats (Join-Path $root 'data/trade_stats.json')
if ($LASTEXITCODE -ne 0) { throw "moddb-gen basarisiz (cikis $LASTEXITCODE)" }
Write-Host 'tamam'
