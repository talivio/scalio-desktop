<#
.SYNOPSIS
  Tests scalio.nsi with a variant in which every name is replaced (/DTEST_ID). One command:

    powershell -NoProfile -ExecutionPolicy Bypass -File tauri\installer\test-installer.ps1

.DESCRIPTION
  An installed Scalio is never touched: before anything runs, the script proves that neither the
  preprocessed script nor the compiled test installer holds a real name, and it compares a listing of
  the real install folder and its registry keys before and after.

  Use Windows PowerShell or an MSI-installed pwsh. A Store-installed pwsh sees a private copy of HKCU
  and %LOCALAPPDATA%; the script refuses to run there.

  Not covered, needs a person or another machine: UAC and the per-machine Inno install (HKLM), the
  questions of an interactive run, a machine without the WebView2 Runtime.
#>
[CmdletBinding()]
param(
    [string]$WorkDir = (Join-Path $env:TEMP 'tlvtest-installer'),
    [string]$MakeNsis,
    [string]$Kit,
    [string]$WebView2
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2

$buildRoot = Join-Path $env:USERPROFILE 'talivio-build'
if (-not $MakeNsis) { $MakeNsis = Join-Path $buildRoot 'tools\NSIS\makensis.exe' }
if (-not $WebView2) { $WebView2 = Join-Path $buildRoot 'tools\MicrosoftEdgeWebview2Setup.exe' }
if (-not $Kit) { $Kit = if ($env:TALIVIO_DESKTOP) { $env:TALIVIO_DESKTOP } else { @((Get-Item (Join-Path $PSScriptRoot '..\vendor\talivio-desktop')).Target)[0] } }
$csc = Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
foreach ($f in $MakeNsis, $WebView2, $csc, (Join-Path $Kit 'design\installer\out\nsis-header.bmp')) {
    if (-not (Test-Path -LiteralPath $f)) { throw "missing: $f" }
}

Add-Type -Namespace TlvTest -Name Native -MemberDefinition '[DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern int GetCurrentPackageFullName(ref int length, System.Text.StringBuilder name);'
$length = 0
if ([TlvTest.Native]::GetCurrentPackageFullName([ref]$length, $null) -ne 15700) {
    throw 'This PowerShell is a Store app: HKCU and %LOCALAPPDATA% may be a private copy. Use powershell.exe.'
}

# ── Names ───────────────────────────────────────────────────────────────────
$id = [guid]::NewGuid().ToString('N').Substring(0, 6)
$product = "TlvTest-$id"                      # as in scalio.nsi
$uninstallRoot = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
$uninstallKey = "HKCU:\$uninstallRoot\com.talivio.tlvtest-$id"
$dirKey = "HKCU:\Software\Talivio\$product"
$innoKey = "HKCU:\$uninstallRoot\{TLVTEST-$id}_is1"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\Talivio\$product"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "Talivio\$product.lnk"
$dataDirs = @(
    (Join-Path $env:APPDATA "Talivio\$product"),
    (Join-Path $env:LOCALAPPDATA "Talivio\$product"),
    (Join-Path $env:LOCALAPPDATA $product)
)
$exe = Join-Path $installDir "$product.exe"
$uninstaller = Join-Path $installDir 'Uninstall.exe'

# "scalio" also covers com.talivio.scalio, Scalio.exe and every folder and key.
$realNames = 'scalio', '28087688-645D-40AA-9214-C350CA80F6AE'

$run = Join-Path $WorkDir $id
if ($run -match 'scalio') { throw "The work folder must not hold a real name: $run" }
$log = Join-Path $run 'dummy.log'
$started = New-Object System.Collections.Generic.List[System.Diagnostics.Process]
$failures = New-Object System.Collections.Generic.List[string]
$results = New-Object System.Collections.Generic.List[string]

function Assert([bool]$ok, [string]$what) {
    if ($ok) { Write-Host "   ok    $what" }
    else { Write-Host "   FAIL  $what" -ForegroundColor Red; $failures.Add("${script:test}: $what") }
}
function Test-Case([string]$name, [scriptblock]$body) {
    $script:test = $name
    Write-Host "== $name" -ForegroundColor Cyan
    $before = $failures.Count
    try { & $body } catch { Assert $false "exception: $_" }
    $results.Add($(if ($failures.Count -eq $before) { "PASS  $name" } else { "FAIL  $name" }))
}
function Read-Log { if (Test-Path -LiteralPath $log) { @(Get-Content -LiteralPath $log) } else { @() } }
function Reset-Log { Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue }
function Wait-Until([scriptblock]$condition, [int]$seconds = 20) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $condition)) {
        if ($watch.Elapsed.TotalSeconds -gt $seconds) { return $false }
        Start-Sleep -Milliseconds 200
    }
    $true
}
function Start-Own([string]$file, [string]$arguments) {
    if ($file -match 'scalio') { throw "refusing to start $file" }
    $p = if ($arguments) { Start-Process -FilePath $file -ArgumentList $arguments -PassThru } else { Start-Process -FilePath $file -PassThru }
    $null = $p.Handle # keeps ExitCode readable
    $started.Add($p)
    $p
}
function Invoke-Setup([string]$arguments) {
    $p = Start-Own $script:setup $arguments
    if (-not $p.WaitForExit(150000)) { throw "the installer did not finish: $arguments" }
    $p.ExitCode
}
function Start-Dummy([string]$arguments) {
    $p = Start-Own $exe $arguments
    if (-not (Wait-Until { (Read-Log) -match '^ready' })) { throw 'the dummy app did not start' }
    $p
}
# NSIS uninstallers go on from a copy in %TEMP% and return at once: wait for the result.
function Invoke-Uninstall([int]$seconds = 60) {
    $null = (Start-Own $uninstaller '/S').WaitForExit(30000)
    $null = Wait-Until { -not (Test-Path -LiteralPath $uninstaller) -and -not (Test-Path -LiteralPath $uninstallKey) } $seconds
    Start-Sleep -Milliseconds 500
}
function Get-Listing([string]$folder) {
    if (-not (Test-Path -LiteralPath $folder)) { return "absent: $folder" }
    (Get-ChildItem -LiteralPath $folder -Recurse -Force | Sort-Object FullName | ForEach-Object {
            '{0}|{1}|{2}' -f $_.FullName, $(if ($_.PSIsContainer) { 'dir' } else { $_.Length }), $_.LastWriteTimeUtc.Ticks
        }) -join "`n"
}
function Get-RealState([string]$name) {
    $file = Join-Path $run "real-$name.txt"
    $keys = foreach ($key in "HKCU\$uninstallRoot\com.talivio.scalio", 'HKCU\Software\Talivio\Scalio') {
        $export = Join-Path $run 'export.reg'
        Remove-Item -LiteralPath $export -ErrorAction SilentlyContinue
        & cmd.exe /c "reg.exe export `"$key`" `"$export`" /y >nul 2>&1"
        if (Test-Path -LiteralPath $export) { Get-Content -LiteralPath $export -Raw } else { "absent: $key" }
    }
    $link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Talivio\Scalio.lnk'
    $linkState = if (Test-Path -LiteralPath $link) { $i = Get-Item -LiteralPath $link; "$link|$($i.Length)|$($i.LastWriteTimeUtc.Ticks)" } else { "absent: $link" }
    $text = (@(Get-Listing (Join-Path $env:LOCALAPPDATA 'Programs\Talivio\Scalio')) + $keys + $linkState) -join "`n"
    [IO.File]::WriteAllText($file, $text)
    Write-Host ("   real install, {0}: {1} lines in {2}" -f $name, $text.Split("`n").Count, $file)
    $text
}
function Find-RealNames([string]$text) {
    @($realNames | Where-Object { $text.IndexOf($_, [StringComparison]::OrdinalIgnoreCase) -ge 0 })
}
function Invoke-MakeNsis([string[]]$extra) {
    # From the script's folder, with a relative name: no path of the source tree gets into the output.
    Push-Location $PSScriptRoot
    try {
        $out = & cmd.exe /c "`"$MakeNsis`" $($extra -join ' ') scalio.nsi 2>&1"
        [pscustomobject]@{ Code = $LASTEXITCODE; Text = ($out -join "`n") }
    } finally { Pop-Location }
}
function New-FakeInno {
    $folder = Join-Path $run 'inno'
    $null = New-Item -ItemType Directory -Force $folder
    $file = Join-Path $folder 'unins000.exe'
    Copy-Item -LiteralPath $dummy -Destination $file -Force
    $null = New-Item -Path $innoKey -Force
    Set-ItemProperty -LiteralPath $innoKey -Name UninstallString -Value "`"$file`""
}
function Remove-FakeInno { if (Test-Path -LiteralPath $innoKey) { Remove-Item -LiteralPath $innoKey } }

$dummySource = @'
using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Windows.Forms;

// Stands in for the app and for an Inno uninstaller; records what happens to it.
class Dummy : Form {
    static bool stubborn;
    protected override bool ShowWithoutActivation { get { return true; } }
    Dummy() {
        // Like the real main window: visible and without an owner, or taskkill sends it no WM_CLOSE.
        // (ShowInTaskbar = false would give it an owner; a tool window is not in the taskbar either.)
        Text = "Installer test"; Opacity = 0; FormBorderStyle = FormBorderStyle.FixedToolWindow; Width = Height = 50;
        Shown += delegate { Log("ready"); };
        FormClosing += delegate(object s, FormClosingEventArgs e) {
            Log("close-requested");
            if (stubborn) { e.Cancel = true; return; }
            Thread.Sleep(2000); // the engine has to stop
        };
    }
    static void Log(string text) {
        string file = Environment.GetEnvironmentVariable("TLVTEST_LOG");
        if (string.IsNullOrEmpty(file)) return;
        for (int i = 0; i < 50; i++) {
            try { File.AppendAllText(file, text + "\r\n"); return; } catch (IOException) { Thread.Sleep(20); }
        }
    }
    [STAThread]
    static int Main(string[] args) {
        string all = string.Join(" ", args);
        string self = Process.GetCurrentProcess().MainModule.FileName;
        if (Path.GetFileName(self).StartsWith("unins", StringComparison.OrdinalIgnoreCase)) {
            Log("inno-uninstall " + all);
            // Like Inno: the uninstaller's own file goes away when it is done.
            Thread.Sleep(1000);
            File.Move(self, self + "." + Guid.NewGuid().ToString("N") + ".done");
            Log("inno-done");
            return 0;
        }
        if (all.StartsWith("--close-after ")) {
            Log("ready");
            Thread.Sleep(int.Parse(args[1]));
        } else if (all == "--window" || all == "--stubborn") {
            stubborn = all == "--stubborn";
            Application.Run(new Dummy());
        } else {
            Log("start [" + all + "]");
            return 0;
        }
        Log("exited-clean");
        return 0;
    }
}
'@

Write-Host "Test id $id, work folder $run"
$null = New-Item -ItemType Directory -Force $run
$oldLog = $env:TLVTEST_LOG
$realBefore = Get-RealState 'before'
$ready = $false
try {
    # ── Build ───────────────────────────────────────────────────────────────
    $payload = Join-Path $run 'payload'
    $out = Join-Path $run 'out'
    $null = New-Item -ItemType Directory -Force $payload, $out
    $source = Join-Path $run 'dummy.cs'
    $dummy = Join-Path $payload "$product.exe"
    [IO.File]::WriteAllText($source, $dummySource)
    & $csc /nologo /target:winexe /out:$dummy /reference:System.Windows.Forms.dll $source
    if ($LASTEXITCODE -ne 0) { throw 'csc failed' }

    # The other files of the payload, as the script names them.
    $names = @([regex]::Matches([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'scalio.nsi')), '(?m)^  !insertmacro \$\{ACTION\} "(.+)"') | ForEach-Object { $_.Groups[1].Value })
    if ($names.Count -lt 8) { throw 'no payload files found in scalio.nsi' }
    foreach ($n in $names) {
        $path = Join-Path $payload $n
        $null = New-Item -ItemType Directory -Force (Split-Path $path)
        [IO.File]::WriteAllText($path, "payload $n")
    }

    $common = @('/INPUTCHARSET', 'UTF8', '/DVERSION=9.9.9', '/DVERSION4=9.9.9.0', "/DPAYLOAD=$payload", "/DOUTDIR=$out", "/DKIT=$Kit", "/DWEBVIEW2=$WebView2")
    $testArgs = @("/DTEST_ID=$id") + $common
    $script:setup = Join-Path $out "${product}_9.9.9_x86_64-setup.exe"

    # ── Proof: no real name in the test variant. Nothing runs before this. ──
    Test-Case 'proof: the test variant holds no real name' {
        $real = Invoke-MakeNsis (@('/V1', '/PPO') + $common)
        Assert (@(Find-RealNames $real.Text).Count -eq $realNames.Count) 'the search finds the real names in the real variant (control)'
        $test = Invoke-MakeNsis (@('/V1', '/PPO') + $testArgs)
        [IO.File]::WriteAllText((Join-Path $run 'preprocessed.txt'), $test.Text)
        Assert ($test.Code -eq 0 -and $test.Text.Contains($product)) 'the test variant was preprocessed'
        $found = @(Find-RealNames $test.Text)
        Assert ($found.Count -eq 0) "preprocessed script: no real name$(if ($found) { " (found: $found)" })"

        $built = Invoke-MakeNsis (@('/V2', '/WX') + $testArgs)
        Assert ($built.Code -eq 0 -and (Test-Path -LiteralPath $setup)) "makensis, test variant, no warnings $($built.Text)"
        $bytes = [IO.File]::ReadAllBytes($setup)
        $texts = @(
            [Text.Encoding]::GetEncoding(28591).GetString($bytes),
            [Text.Encoding]::Unicode.GetString($bytes),
            [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)
        )
        Assert (@($texts | Where-Object { $_.Contains("com.talivio.tlvtest-$id") }).Count -gt 0) 'names are readable in the compiled file (control)'
        $found = @($texts | ForEach-Object { Find-RealNames $_ })
        Assert ($found.Count -eq 0) "compiled installer: no real name$(if ($found) { " (found: $found)" })"
    }
    if ($failures.Count) { throw 'The test variant is not proven safe. Nothing was run.' }

    Test-Case 'real variant compiles without warnings (never run)' {
        $only = Join-Path $run 'compile-only'
        $null = New-Item -ItemType Directory -Force $only
        Copy-Item -Path (Join-Path $payload '*') -Destination $only -Recurse
        Copy-Item -LiteralPath $dummy -Destination (Join-Path $only 'Scalio.exe')
        $built = Invoke-MakeNsis (@('/V2', '/WX') + ($common -notmatch 'PAYLOAD|OUTDIR') + @("/DPAYLOAD=$only", "/DOUTDIR=$only"))
        Assert ($built.Code -eq 0 -and (Test-Path -LiteralPath (Join-Path $only 'Scalio_9.9.9_x86_64-setup.exe'))) "makensis $($built.Text)"
        Remove-Item -LiteralPath $only -Recurse
    }

    # A test must not install the runtime on this machine.
    $client = '\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    $found = foreach ($k in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\Software') {
        $v = Get-ItemProperty -LiteralPath "$k$client" -ErrorAction SilentlyContinue
        if ($v -and $v.PSObject.Properties['pv'] -and $v.pv -and $v.pv -ne '0.0.0.0') { $v.pv }
    }
    if (-not $found) { throw 'WebView2 Runtime not found here: the tests would install it' }
    foreach ($p in @($installDir, $shortcut, $uninstallKey, $dirKey, $innoKey) + $dataDirs) {
        if (Test-Path -LiteralPath $p) { throw "already exists: $p" }
    }
    $ready = $true

    $env:TLVTEST_LOG = $log
    foreach ($d in $dataDirs) {
        $null = New-Item -ItemType Directory -Force (Join-Path $d 'settings')
        [IO.File]::WriteAllText((Join-Path $d 'session.dat'), 'user data')
        [IO.File]::WriteAllText((Join-Path $d 'settings\kept.json'), '{}')
    }
    # The parent folder holds a slightly older time of a new folder until that is opened once: the first
    # listing brings it up to date, the second one counts.
    $null = $dataDirs | ForEach-Object { Get-Listing $_ }
    Start-Sleep -Seconds 1
    $dataBefore = ($dataDirs | ForEach-Object { Get-Listing $_ }) -join "`n"

    # ── Tests ───────────────────────────────────────────────────────────────
    Test-Case 'a) clean silent install, uninstall' {
        Reset-Log
        Assert ((Invoke-Setup '/S') -eq 0) 'install /S exits 0'
        Assert (Test-Path -LiteralPath $exe) "installed to $installDir"
        Assert (@($names | Where-Object { -not (Test-Path -LiteralPath (Join-Path $installDir $_)) }).Count -eq 0) "engine and licences: $($names.Count) files"
        $entry = Get-ItemProperty -LiteralPath $uninstallKey
        Assert ($entry.DisplayName -eq $product -and $entry.DisplayVersion -eq '9.9.9' -and $entry.Publisher -eq 'Talivio') 'uninstall entry: name, version, publisher'
        Assert ($entry.QuietUninstallString -eq "`"$uninstaller`" /S" -and $entry.InstallLocation -eq $installDir) 'uninstall entry: commands, folder'
        Assert ($entry.EstimatedSize -gt 0 -and $entry.NoModify -eq 1 -and $entry.NoRepair -eq 1) "uninstall entry: size $($entry.EstimatedSize) KB"
        Assert ((Get-ItemProperty -LiteralPath $dirKey).InstallDir -eq $installDir) 'install folder remembered'
        Assert (Test-Path -LiteralPath $shortcut) 'Start menu shortcut'
        Start-Sleep -Seconds 1
        Assert (@(Read-Log).Count -eq 0) 'a plain /S install does not start the app'

        $null = New-Item -ItemType Directory -Force (Join-Path $installDir 'own')
        [IO.File]::WriteAllText((Join-Path $installDir 'foreign.txt'), 'foreign')
        [IO.File]::WriteAllText((Join-Path $installDir 'own\foreign.txt'), 'foreign')
        Invoke-Uninstall
        $left = @(Get-ChildItem -LiteralPath $installDir -Recurse -File | ForEach-Object { $_.FullName.Substring($installDir.Length + 1) } | Sort-Object)
        Assert (($left -join ',') -eq 'foreign.txt,own\foreign.txt') "only the foreign files are left ($($left -join ', '))"
        Assert (-not (Test-Path -LiteralPath $uninstallKey) -and -not (Test-Path -LiteralPath $dirKey) -and -not (Test-Path -LiteralPath $shortcut)) 'registry keys and shortcut are gone'
        Remove-Item -LiteralPath $installDir -Recurse

        $null = Invoke-Setup '/S'
        Invoke-Uninstall
        Assert (-not (Test-Path -LiteralPath $installDir)) 'without foreign files the folder is gone too'
    }

    Test-Case 'b) a locked file: the old version stays and is started again' {
        $null = Invoke-Setup '/S'
        foreach ($locked in $exe, (Join-Path $installDir 'engine\realesrgan-ncnn-vulkan.exe')) {
            New-FakeInno; Reset-Log
            $lock = [IO.File]::Open($locked, 'Open', 'Read', 'Read')
            try { $code = Invoke-Setup '/S /UPDATE' } finally { $lock.Dispose() }
            Assert ($code -eq 2) "exit code 2 (got $code): $(Split-Path $locked -Leaf)"
            Assert (Wait-Until { (Read-Log) -contains 'start []' }) 'the old app is started again, without --updated'
            Assert (-not (@(Read-Log) -match 'inno')) 'the older install is not removed'
        }
        Remove-FakeInno; Reset-Log
        Assert ((Invoke-Setup '/S /UPDATE') -eq 0) 'the next update works'
        Assert (Wait-Until { (Read-Log) -contains 'start [--updated]' }) 'started with --updated'
    }

    Test-Case 'c) old Inno install' {
        foreach ($switch in '/SILENT /CLOSEAPPLICATIONS /NORESTART', '/VERYSILENT /SUPPRESSMSGBOXES', '/S /UPDATE', '/S') {
            New-FakeInno; Reset-Log
            $null = Start-Dummy '--close-after 3000'
            if ($switch -eq '/S') { $null = Wait-Until { (Read-Log) -contains 'exited-clean' } }
            Assert ((Invoke-Setup $switch) -eq 0) "$switch exits 0"
            $relaunch = $switch -ne '/S'
            if ($relaunch) { $null = Wait-Until { (Read-Log) -contains 'start [--updated]' } }
            $expected = @('ready', 'exited-clean', 'inno-uninstall /VERYSILENT /SUPPRESSMSGBOXES /NORESTART', 'inno-done') + @(if ($relaunch) { 'start [--updated]' })
            Assert ((@(Read-Log) -join ' > ') -eq ($expected -join ' > ')) "$switch : $(@(Read-Log) -join ' > ')"
        }
        foreach ($switch in '/SILENT /NOLEGACY', '/S /NOLEGACY') {
            New-FakeInno; Reset-Log
            Assert ((Invoke-Setup $switch) -eq 0) "$switch exits 0"
            Start-Sleep -Seconds 1
            Assert (-not (@(Read-Log) -match 'inno')) "$switch : the Inno uninstaller is not called"
        }
        Remove-FakeInno
    }

    Test-Case 'd) the app is running' {
        Reset-Log
        $p = Start-Dummy '--close-after 3000'
        Assert ((Invoke-Setup '/S /UPDATE') -eq 0) 'update exits 0'
        $null = Wait-Until { (Read-Log) -contains 'start [--updated]' }
        Assert ((@(Read-Log) -join ' > ') -eq 'ready > exited-clean > start [--updated]') "update waits, no close request, no kill: $(@(Read-Log) -join ' > ')"
        Assert ($p.ExitCode -eq 0) 'the app ended by itself (exit code 0)'

        Reset-Log
        $p = Start-Dummy '--window'
        Assert ((Invoke-Setup '/S') -eq 0) 'install /S over the running app exits 0'
        Assert ((@(Read-Log) -join ' > ') -eq 'ready > close-requested > exited-clean' -and $p.ExitCode -eq 0) "install /S asks the app to close: $(@(Read-Log) -join ' > ')"

        Reset-Log
        $p = Start-Dummy '--window'
        Invoke-Uninstall
        Assert ((@(Read-Log) -join ' > ') -eq 'ready > close-requested > exited-clean' -and $p.ExitCode -eq 0) "uninstall asks the app to close: $(@(Read-Log) -join ' > ')"
        Assert (-not (Test-Path -LiteralPath $installDir)) "uninstalled $(@(Get-ChildItem -LiteralPath $installDir -Recurse -ErrorAction SilentlyContinue) -join ', ')"

        $null = Invoke-Setup '/S'
        Reset-Log
        $p = Start-Dummy '--stubborn'
        $watch = [Diagnostics.Stopwatch]::StartNew()
        Invoke-Uninstall 90
        Assert ($p.HasExited -and $watch.Elapsed.TotalSeconds -ge 30) ("an app that does not close is ended after 30 s ({0:N0} s)" -f $watch.Elapsed.TotalSeconds)
        Assert ((@(Read-Log) -join ' > ') -eq 'ready > close-requested') "log: $(@(Read-Log) -join ' > ')"
        Assert (-not (Test-Path -LiteralPath $installDir)) "uninstalled $(@(Get-ChildItem -LiteralPath $installDir -Recurse -ErrorAction SilentlyContinue) -join ', ')"
    }

    Test-Case 'e) user data stays untouched' {
        $dataAfter = ($dataDirs | ForEach-Object { Get-Listing $_ }) -join "`n"
        $diff = @(Compare-Object $dataBefore.Split("`n") $dataAfter.Split("`n") | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" })
        Assert ($dataBefore -ceq $dataAfter) "the three data folders are identical (path, size, time) $($diff -join '; ')"
    }
} catch {
    $failures.Add("stopped: $_")
    Write-Host "STOPPED: $_" -ForegroundColor Red
} finally {
    # Only what this run started or created, by its exact names.
    $env:TLVTEST_LOG = $oldLog
    foreach ($p in $started) { if (-not $p.HasExited) { try { $p.Kill(); $null = $p.WaitForExit(5000) } catch { Write-Host "   $_" } } }
    if ($ready) {
        Get-Process -Name $product -ErrorAction SilentlyContinue | Stop-Process -Force
        foreach ($p in @($installDir) + $dataDirs) { if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force } }
        foreach ($p in $uninstallKey, $dirKey, $innoKey, $shortcut) { if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force } }
    }
    foreach ($n in 'payload', 'out', 'inno', 'dummy.cs', 'dummy.log', 'export.reg') {
        $p = Join-Path $run $n
        if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force }
    }
}

Test-Case 'the real install is unchanged' {
    $realAfter = Get-RealState 'after'
    Assert ($realBefore -ceq $realAfter) 'folder listing, uninstall key, folder key and shortcut are identical'
    foreach ($p in @($installDir, $shortcut, $uninstallKey, $dirKey, $innoKey) + $dataDirs) {
        if (Test-Path -LiteralPath $p) { Assert $false "left behind: $p" }
    }
}
Remove-Item -LiteralPath (Join-Path $run 'export.reg') -ErrorAction SilentlyContinue

Write-Host ''
$results | ForEach-Object { Write-Host $_ }
if ($failures.Count) { Write-Host "`n$($failures.Count) failure(s):"; $failures | ForEach-Object { Write-Host "  $_" }; exit 1 }
Write-Host 'All tests passed.'
exit 0
