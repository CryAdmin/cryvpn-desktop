# Ядро Xray, базы geoip/geosite, драйвер Wintun и sing-box для сборки под Windows.
#
# В репозиторий они не входят: это чужие бинарники. Версии и контрольные
# суммы зафиксированы здесь. Скачанное сверяется с суммой, и при
# несовпадении сборка останавливается: подменённое ядро в установщик
# попасть не должно.
$ErrorActionPreference = 'Stop'

$XrayUrl    = 'https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-windows-64.zip'
$XraySha    = '1262522266337b824f07beb8e1375786b437683b3890105469088f8e17e0a69d'
$WintunUrl  = 'https://www.wintun.net/builds/wintun-0.14.1.zip'
$WintunSha  = '07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51'

$root = Split-Path -Parent $PSScriptRoot
$dst  = Join-Path $root 'src-tauri\resources'
$tmp  = Join-Path $env:TEMP ("cryvpn-res-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $dst, $tmp | Out-Null

function Get-Verified($url, $sha, $out) {
  Invoke-WebRequest -Uri $url -OutFile $out -TimeoutSec 300
  $got = (Get-FileHash -Algorithm SHA256 $out).Hash.ToLower()
  if ($got -ne $sha) { throw "Checksum mismatch for $url`n expected $sha`n got      $got" }
}

Get-Verified $XrayUrl $XraySha (Join-Path $tmp 'xray.zip')
Expand-Archive -LiteralPath (Join-Path $tmp 'xray.zip') -DestinationPath (Join-Path $tmp 'xray') -Force
Copy-Item (Join-Path $tmp 'xray\xray.exe'), (Join-Path $tmp 'xray\geoip.dat'), (Join-Path $tmp 'xray\geosite.dat') $dst -Force

Get-Verified $WintunUrl $WintunSha (Join-Path $tmp 'wintun.zip')
Expand-Archive -LiteralPath (Join-Path $tmp 'wintun.zip') -DestinationPath (Join-Path $tmp 'wintun') -Force
Copy-Item (Join-Path $tmp 'wintun\wintun\bin\amd64\wintun.dll') $dst -Force

# sing-box — запасной способ поднять туннель (см. src-tauri/src/engine.rs).
# Готовая сборка весит 82 МБ: в ней десятки протоколов, которые нам не
# нужны. Собираем из исходников только с тем, что нужно туннелю (gVisor).
# Исходники сверяем по коммиту тега.
$SingBoxVersion = 'v1.14.4'
$SingBoxCommit  = 'c005f35300ce76427dc285481ec5695f5b179cd2'
git -c advice.detachedHead=false clone -q --depth 1 --branch $SingBoxVersion https://github.com/SagerNet/sing-box.git (Join-Path $tmp 'sing-box')
$got = (git -C (Join-Path $tmp 'sing-box') rev-parse HEAD).Trim()
if ($got -ne $SingBoxCommit) { throw "sing-box sources mismatch: expected $SingBoxCommit, got $got" }
Push-Location (Join-Path $tmp 'sing-box')
$env:CGO_ENABLED = '0'
go build -tags with_gvisor -trimpath -buildvcs=false -ldflags "-s -w -buildid= -X github.com/sagernet/sing-box/constant.Version=$($SingBoxVersion.TrimStart('v'))" -o (Join-Path $dst 'sing-box.exe') ./cmd/sing-box
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw "sing-box build failed" }

# Служба защиты ИИ — галка «Claude и ChatGPT только через VPN» (см.
# src-tauri/src/guard.rs). Это CryVPN Guard AI, github.com/CryAdmin/CryGUARD
# (MIT). Собираем из исходников, сверяем коммит метки.
$GuardVersion = 'v1.2.5'
$GuardCommit  = 'ab005e9670fad4609c74e92c7df27ec48fd90664'
git -c advice.detachedHead=false clone -q --depth 1 --branch $GuardVersion https://github.com/CryAdmin/CryGUARD.git (Join-Path $tmp 'cryguard')
$got = (git -C (Join-Path $tmp 'cryguard') rev-parse HEAD).Trim()
if ($got -ne $GuardCommit) { throw "CryGUARD sources mismatch: expected $GuardCommit, got $got" }
cargo build --release --locked --manifest-path (Join-Path $tmp 'cryguard\windows\Cargo.toml') --bin cryguard-ctl --target-dir (Join-Path $tmp 'cryguard-target')
if ($LASTEXITCODE -ne 0) { throw "CryGUARD build failed" }
Copy-Item (Join-Path $tmp 'cryguard-target\release\cryguard-ctl.exe') $dst -Force

Remove-Item $tmp -Recurse -Force
Get-ChildItem $dst | ForEach-Object { $_.Name + ' - ' + [math]::Round($_.Length/1MB,2) + ' MB' }
