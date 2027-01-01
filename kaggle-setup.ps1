param(
    [string]$DatasetSlug = "karaoke-music",
    [switch]$Public
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$MusicDir = Join-Path $Root "music"
$ConfigPath = Join-Path $Root "config.json"
$ExePath = Join-Path $Root "music-rust\music.exe"
$KaggleJson = Join-Path $env:USERPROFILE ".kaggle\kaggle.json"

Write-Host "=== Thiet lap Kaggle Dataset cho Music CMD ===" -ForegroundColor Cyan

if (!(Test-Path $KaggleJson)) {
    Write-Host ""
    Write-Host "[!] Chua tim thay tep khoa: $KaggleJson" -ForegroundColor Yellow
    Write-Host "Hay lam 3 buoc sau de lay kaggle.json:" -ForegroundColor White
    Write-Host "  1. Mo https://www.kaggle.com/settings -> muc 'API'"
    Write-Host "  2. Nhan 'Create New Token' de tai tep kaggle.json"
    Write-Host "  3. Tao thu muc '$env:USERPROFILE\.kaggle' va chep kaggle.json vao do"
    Write-Host ""
    Write-Host "Sau do chay lai: .\kaggle-setup.ps1" -ForegroundColor Green
    exit 1
}

$Creds = Get-Content $KaggleJson -Raw | ConvertFrom-Json
$Username = $Creds.username.Trim()
if ([string]::IsNullOrWhiteSpace($Username) -or [string]::IsNullOrWhiteSpace($Creds.key)) {
    throw "Tep kaggle.json khong hop le (thieu username hoac key)."
}

$DatasetId = "$Username/$DatasetSlug"
$IsPrivate = -not $Public.IsPresent
Write-Host "Dataset: $DatasetId (isPrivate=$IsPrivate)" -ForegroundColor Green

if (!(Get-Command kaggle -ErrorAction SilentlyContinue)) {
    Write-Host "Dang cai dat kaggle CLI qua pip..." -ForegroundColor Cyan
    python -m pip install --upgrade kaggle
    if ($LASTEXITCODE -ne 0) {
        throw "Khong cai duoc kaggle CLI. Hay kiem tra Python/pip."
    }
}

if (!(Test-Path $MusicDir)) {
    throw "Khong tim thay thu muc nhac: $MusicDir"
}

Write-Host "Dang tao manifest library.json tu thu muc music..." -ForegroundColor Cyan
& $ExePath --export-manifest
if ($LASTEXITCODE -ne 0) {
    throw "Khong tao duoc library.json."
}

$MetaPath = Join-Path $MusicDir "dataset-metadata.json"
$Meta = [ordered]@{
    title     = $DatasetSlug
    id        = $DatasetId
    isPrivate = $IsPrivate
    licenses  = @(@{ name = "other" })
}
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($MetaPath, ($Meta | ConvertTo-Json -Depth 5), $Utf8NoBom)

Write-Host "Dang kiem tra/upload toan bo nhac len Kaggle..." -ForegroundColor Cyan
$exists = $false
try {
    kaggle datasets status $DatasetId *> $null
    if ($LASTEXITCODE -eq 0) { $exists = $true }
} catch {
    $exists = $false
}

if ($exists) {
    Write-Host "Dataset da ton tai -> dang tao phien ban moi..." -ForegroundColor Yellow
    kaggle datasets version -p $MusicDir -m "Sync music library" --dir-mode zip
} else {
    Write-Host "Dang tao Dataset moi ($DatasetId)..." -ForegroundColor Green
    kaggle datasets create -p $MusicDir --dir-mode zip
}
if ($LASTEXITCODE -ne 0) {
    throw "Upload len Kaggle that bai."
}

Write-Host "Dang cap nhat config.json de bat che do Kaggle..." -ForegroundColor Cyan
$Cfg = Get-Content $ConfigPath -Raw | ConvertFrom-Json
$KaggleObj = [ordered]@{
    enabled     = $true
    dataset     = $DatasetId
    private     = $IsPrivate
    clean_cache = $true
}
if ($Cfg.PSObject.Properties["kaggle"]) {
    $Cfg.kaggle = $KaggleObj
} else {
    $Cfg | Add-Member -NotePropertyName "kaggle" -NotePropertyValue $KaggleObj
}
[System.IO.File]::WriteAllText($ConfigPath, ($Cfg | ConvertTo-Json -Depth 10), $Utf8NoBom)

Write-Host ""
Write-Host "=== HOAN TAT ===" -ForegroundColor Green
Write-Host "1. Cho khoang 10-30 giay de Kaggle xu ly dataset."
Write-Host "2. Chay Music.cmd de test nghe nhac & loi tu Kaggle."
Write-Host "3. Khi thay chay on dinh, ban co the xoa thu muc '$MusicDir' (va library.json/dataset-metadata.json) cho sach se."
