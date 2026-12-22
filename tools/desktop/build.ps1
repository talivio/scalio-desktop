<#
.SYNOPSIS
  Builds the Scalio Windows installer from the Tauri app in tauri/ (Talivio desktop standard).

.EXAMPLE
  pwsh tools/desktop/build.ps1 -Channel beta             # build + sign the update manifest
  pwsh tools/desktop/build.ps1 -Channel beta -Publish    # + upload to talivio.com

.DESCRIPTION
  1. Mirrors tauri/ and the talivio-desktop kit (design/, keys/) to %USERPROFILE%\talivio-build\scalio\src and
     builds there, outside any synced folder.
  2. UI checks: i18n (app and shell), typecheck, tests.
  3. tauri build --no-bundle with the channel baked in, then Scalio.exe --selftest.
  4. Authenticode for the exe and the installer when SCALIO_SIGN_THUMBPRINT is set.
  5. The engine (tools/fetch-engine.ps1, pinned by SHA-256) and NSIS (tauri/installer/scalio.nsi) -> dist\Scalio_<version>_x86_64-setup.exe, notes.md, release.json.
  6. With -Sign or -Publish the kit signs the update manifest (minisign); -Publish uploads it. The kit reads the key
     itself; this script only looks whether the file exists.

  Version = src-tauri/tauri.conf.json `version`, the only source.
  Notes = -Notes "text", else tools/desktop/notes/<version>.md when it exists.
  -NoBuild packs the exe of the last build again (steps 1 and 2 are skipped as well).

  For local tests, not with -Publish: -Version 0.4.0-beta.9 (other version from the same source),
  -DesktopHost http://127.0.0.1:8765 (host written into the manifest; the app itself always asks
  talivio.com).
#>
[CmdletBinding()]
param(
    [ValidateSet('beta', 'stable')][string]$Channel = 'beta',
    [switch]$Publish,
    [switch]$Sign,
    [switch]$NoBuild,
    [string]$Version = '',
    [string]$DesktopHost = '',
    [string]$Notes = '',
    [string]$MinSupported = ''
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$App = 'scalio'
$Name = 'Scalio'
$SignEnv = 'SCALIO_SIGN_THUMBPRINT'
$SemVer = '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-beta\.(0|[1-9]\d*))?$'

$Repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Tauri = Join-Path $Repo 'tauri'
$Kit = @(
    $env:TALIVIO_DESKTOP,
    (Join-Path (Split-Path $Repo -Parent) 'talivio-desktop'),
    (Join-Path $Tauri 'vendor\talivio-desktop') # made by npm run link-kit
) | Where-Object { $_ -and (Test-Path (Join-Path $_ 'STANDARD.md')) } | Select-Object -First 1
if (-not $Kit) { throw 'talivio-desktop kit not found (set TALIVIO_DESKTOP)' }

$BuildRoot = if ($env:TALIVIO_BUILD_ROOT) { $env:TALIVIO_BUILD_ROOT } else { Join-Path $env:USERPROFILE 'talivio-build' }
$Root = Join-Path $BuildRoot 'scalio'
$Mirror = Join-Path $Root 'src\scalio'
$MirrorKit = Join-Path $Root 'src\talivio-desktop'
$Dist = Join-Path $Root 'dist'
$Exe = Join-Path $Mirror "src-tauri\target\release\$Name.exe"
$Stamp = Join-Path $Root 'build.json' # what the exe in the mirror was built from
if ($Root -match '(?i)dropbox') { throw "Build dir must be outside Dropbox: $Root" }

function Step([string]$text) { Write-Host "==> $text" -ForegroundColor Cyan }
function Invoke-Checked([string]$what, [scriptblock]$command) {
    & $command
    if ($LASTEXITCODE -ne 0) { throw "$what failed ($LASTEXITCODE)" }
}
function Sync-Tree([string]$from, [string]$to, [string[]]$excludeDirs) {
    New-Item -ItemType Directory -Force $to | Out-Null
    & robocopy $from $to /MIR /XD @excludeDirs /XJ /NFL /NDL /NJH /NJS /NP /R:1 /W:1 | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy $from failed ($LASTEXITCODE)" }
    $global:LASTEXITCODE = 0
}

# ── Version ─────────────────────────────────────────────────────────────────
if ($Publish -and ($Version -or $DesktopHost)) { throw '-Version / -DesktopHost are for local tests; not with -Publish' }
$ver = if ($Version) { $Version } else { (Get-Content -Raw (Join-Path $Tauri 'src-tauri\tauri.conf.json') | ConvertFrom-Json).version }
if ($ver -notmatch $SemVer) { throw "Version '$ver' is not MAJOR.MINOR.PATCH[-beta.N]" }
if ($Channel -eq 'stable' -and $ver.Contains('-')) { throw "A pre-release version ($ver) cannot go to the stable channel" }
if ($MinSupported -and $MinSupported -notmatch $SemVer) { throw "-MinSupported '$MinSupported' is not a version" }
$setupName = "${Name}_${ver}_x86_64-setup.exe"

$commit = (& git -C $Repo rev-parse --short=12 HEAD).Trim()
if (& git -C $Repo status --porcelain -- $Tauri) {
    # The mirror is the working tree. A published package always matches a commit.
    if ($Publish) { throw 'uncommitted changes in tauri/: commit them before -Publish' }
    $commit += '-dirty'
}
Step "$Name $ver | $Channel | $commit"

# ── 1-3. Mirror, checks, build ──────────────────────────────────────────────
if (-not $NoBuild) {
    Step "Mirror -> $Mirror"
    # node_modules and target stay in the mirror between builds.
    Sync-Tree $Tauri $Mirror @('node_modules', 'target', 'dist', 'gen', 'vendor', 'engine')
    foreach ($d in 'design', 'keys') { Sync-Tree (Join-Path $Kit $d) (Join-Path $MirrorKit $d) @('node_modules', 'out-tmp') }
    Push-Location $Mirror
    $saved = @{}
    foreach ($n in 'TALIVIO_CHANNEL', 'TALIVIO_DESKTOP', 'CARGO_TARGET_DIR', 'PATH') { $saved[$n] = [Environment]::GetEnvironmentVariable($n) }
    try {
        $env:TALIVIO_CHANNEL = $Channel
        $env:TALIVIO_DESKTOP = $MirrorKit
        $env:CARGO_TARGET_DIR = $null
        $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

        Step 'npm ci'
        Invoke-Checked 'link-kit' { node scripts\link-kit.mjs }
        Invoke-Checked 'npm ci' { npm ci --no-audit --no-fund | Out-Null }
        Step 'UI checks'
        Invoke-Checked 'i18n check (app)' { npm run --silent i18n:check }
        Invoke-Checked 'i18n check (shell)' { node (Join-Path $MirrorKit 'design\shell\react\scripts\i18n-check.mjs') }
        Invoke-Checked 'typecheck' { npm run --silent typecheck }
        Invoke-Checked 'UI tests' { npm run --silent test }

        Step 'tauri build'
        Remove-Item $Stamp, $Exe -ErrorAction SilentlyContinue
        $tauriArgs = @('build', '--no-bundle')
        if ($Version) {
            $override = Join-Path $Root 'version-override.json'
            @{ version = $Version } | ConvertTo-Json | Set-Content -Encoding utf8NoBOM $override
            $tauriArgs += @('--config', $override)
        }
        $tauriArgs += @('--', '-j', '2')
        # Not through npx or npm: both treat "--" as their own.
        Invoke-Checked 'tauri build' { node node_modules\@tauri-apps\cli\tauri.js @tauriArgs }
        Invoke-Checked 'licence texts' { node scripts\licenses.mjs --out (Join-Path $Root 'THIRD-PARTY-LICENSES.txt') }
        [ordered]@{ version = $ver; channel = $Channel; commit = $commit } | ConvertTo-Json | Set-Content -Encoding utf8NoBOM $Stamp
    } finally {
        foreach ($n in $saved.Keys) { [Environment]::SetEnvironmentVariable($n, $saved[$n]) }
        Pop-Location
    }
}
if (-not (Test-Path $Exe)) { throw "no build: $Exe" }
$built = (Get-Item $Exe).VersionInfo.ProductVersion
if ($built -ne $ver) { throw "$Exe is version '$built', not '$ver': build again" }
if ($Publish -and $NoBuild) {
    $last = if (Test-Path $Stamp) { Get-Content -Raw $Stamp | ConvertFrom-Json } else { $null }
    if (-not $last -or $last.version -ne $ver -or $last.channel -ne $Channel -or $last.commit -ne $commit) {
        throw 'the last build has another version, channel or commit: publish without -NoBuild'
    }
}

# ── Payload: the exe, the licence texts and the engine ──────────────────────
$engine = Join-Path $Tauri 'engine'
if (-not (Test-Path (Join-Path $engine 'realesrgan-ncnn-vulkan.exe'))) {
    Step 'Fetch the engine'
    Invoke-Checked 'fetch-engine' { & (Join-Path $Repo 'tools\fetch-engine.ps1') -Destination $engine }
}
$payload = Join-Path $Root 'payload'
Remove-Item -Recurse -Force $payload -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $payload, $Dist | Out-Null
Copy-Item $Exe, (Join-Path $Root 'THIRD-PARTY-LICENSES.txt') $payload
Copy-Item $engine (Join-Path $payload 'engine') -Recurse
$nsi = Get-Content -Raw (Join-Path $Tauri 'installer\scalio.nsi')
$listed = @([regex]::Matches($nsi, '(?m)^  !insertmacro \$\{ACTION\} "(.+)"') | ForEach-Object { $_.Groups[1].Value }) + "$Name.exe"
$given = @(Get-ChildItem $payload -Recurse -File | ForEach-Object { $_.FullName.Substring($payload.Length + 1) })
$difference = Compare-Object $listed $given
if ($difference) { throw "payload and EachFile in scalio.nsi differ: $($difference | Out-String)" }

Step 'Self-test'
$run = Start-Process (Join-Path $payload "$Name.exe") -ArgumentList '--selftest' -PassThru -WindowStyle Hidden
$null = $run.Handle # keeps ExitCode readable
if (-not $run.WaitForExit(90000)) { $run.Kill(); throw '--selftest did not finish in 90 s' }
if ($run.ExitCode -ne 0) { throw "--selftest failed ($($run.ExitCode))" }

# WebView2 Evergreen bootstrapper, for machines without the runtime.
$webView2 = Join-Path $BuildRoot 'tools\MicrosoftEdgeWebview2Setup.exe'
if (-not (Test-Path $webView2)) {
    New-Item -ItemType Directory -Force (Split-Path $webView2) | Out-Null
    Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $webView2
}
$signature = Get-AuthenticodeSignature $webView2
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
    throw "not signed by Microsoft: $webView2"
}

# ── Authenticode (no certificate yet: unsigned) ─────────────────────────────
$thumbprint = [Environment]::GetEnvironmentVariable($SignEnv)
$signtool = $null
if ($thumbprint) {
    $signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $signtool) { throw 'signtool.exe not found (Windows SDK)' }
}
function Add-Signature([string]$file, [string]$description) {
    if (-not $signtool) { return }
    Invoke-Checked "Authenticode signing of $file" {
        & $signtool.FullName sign /sha1 $thumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /d $description $file
    }
}
Add-Signature (Join-Path $payload "$Name.exe") $Name

# ── NSIS ────────────────────────────────────────────────────────────────────
Step 'NSIS'
$makensis = @(
    $env:TALIVIO_MAKENSIS,
    # A Store-installed pwsh does not see %LOCALAPPDATA%\tauri: a copy of that folder is here.
    (Join-Path $BuildRoot 'tools\NSIS\makensis.exe'),
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
    "$env:ProgramFiles\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $makensis) { throw 'makensis not found (NSIS 3; Tauri ships one in %LOCALAPPDATA%\tauri\NSIS)' }

# Only this script's own output of earlier runs.
Get-ChildItem $Dist -File | Where-Object { $_.Name -in 'notes.md', 'release.json' -or $_.Name -like "${Name}_*-setup.exe*" } | Remove-Item
$setup = Join-Path $Dist $setupName
Push-Location (Join-Path $Tauri 'installer')
try {
    Invoke-Checked 'makensis' {
        & $makensis /V2 /WX /INPUTCHARSET UTF8 "/DVERSION=$ver" "/DVERSION4=$(($ver -split '-')[0]).0" "/DPAYLOAD=$payload" `
            "/DOUTDIR=$Dist" "/DKIT=$Kit" "/DWEBVIEW2=$webView2" "$App.nsi"
    }
} finally { Pop-Location }
if (-not (Test-Path $setup)) { throw "$setupName was not produced" }
Add-Signature $setup "$Name Setup"

# ── release.json (talivio-desktop/tools/release.mjs) ────────────────────────
$release = [ordered]@{
    app           = $App
    version       = $ver
    notes_file    = $null
    min_supported = if ($MinSupported) { $MinSupported } else { $null }
    commit        = $commit
    targets       = @([ordered]@{ os = 'windows'; arch = 'x86_64'; file = $setupName })
}
$notesFile = Join-Path $PSScriptRoot "notes\$ver.md"
if ($Notes) {
    Set-Content -Encoding utf8NoBOM (Join-Path $Dist 'notes.md') $Notes
    $release.notes_file = 'notes.md'
} elseif (Test-Path $notesFile) {
    Copy-Item $notesFile (Join-Path $Dist 'notes.md')
    $release.notes_file = 'notes.md'
}
$release | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8NoBOM (Join-Path $Dist 'release.json')

$sha = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
Write-Host ('   {0} | {1:N1} MB | sha256 {2}' -f $setupName, ((Get-Item $setup).Length / 1MB), $sha) -ForegroundColor Green
if (-not $signtool) { Write-Host '   UNSIGNED (Authenticode): SmartScreen warning expected until a certificate exists.' -ForegroundColor Yellow }

# ── Update manifest: sign, upload with -Publish ─────────────────────────────
if ($Sign -or $Publish) {
    $key = if ($env:TALIVIO_DESKTOP_UPDATE_KEY) { $env:TALIVIO_DESKTOP_UPDATE_KEY } else { Join-Path $env:USERPROFILE '.secrets\talivio-desktop-update.key' }
    if (-not (Test-Path $key)) { throw "update signing key missing: $key" }
    Step $(if ($Publish) { 'Sign + publish' } else { 'Sign the manifest (not published)' })
    $oldHost = $env:TALIVIO_DESKTOP_HOST
    try {
        $env:TALIVIO_DESKTOP_HOST = if ($DesktopHost) { $DesktopHost } else { $null }
        $kitArgs = @((Join-Path $Kit 'tools\release.mjs'), '--release', (Join-Path $Dist 'release.json'), '--channel', $Channel)
        if ($Publish) { $kitArgs += '--publish' }
        Invoke-Checked 'release.mjs' { node @kitArgs }
    } finally { $env:TALIVIO_DESKTOP_HOST = $oldHost }
}
Step "Done -> $Dist"
