#requires -Version 5.1
# Alle erzeugten Quellen liegen in einer privaten Kopie. Nur die fertige EXE
# geht in Tray. Arbeitsordner und Umgebung des Aufrufers bleiben unveraendert.
param([string]$TrayFolder = $PSScriptRoot, [switch]$Tests)

Set-StrictMode -Version 3
$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$repo = Split-Path -Parent $TrayFolder

function Copy-TraySources([string]$work) {
    $files = @{}
    foreach ($line in [IO.File]::ReadAllLines((Join-Path $TrayFolder 'r21.sha256'), $utf8)) {
        if ($line -cnotmatch '^([0-9a-f]{64})  (Cargo\.(?:toml|lock)|src/(?:[a-z0-9_]+/)*[a-z0-9_]+\.rs)$') {
            throw 'Ungueltige Zeile in r21.sha256'
        }
        $digest = $Matches[1]
        $file = $Matches[2]
        if ($files.ContainsKey($file)) { throw "Doppelter r21-Pfad: $file" }
        $files[$file] = $true
        $copy = Join-Path $work $file
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($copy))
        [IO.File]::Copy((Join-Path $repo $file), $copy)
        if ((Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash -ne $digest) {
            throw "Abweichender r21-Stand: $file (LF-Zeilenenden erforderlich)"
        }
    }
    if ($files.Count -ne 24) { throw 'Unvollstaendige r21-Pruefliste' }

    $src = Join-Path $work 'src'
    $lib = Join-Path $src 'lib.rs'
    $code = [IO.File]::ReadAllText($lib, $utf8)
    # Gleiche Beobachtungspunkte wie im bisherigen Tray-Bau.
    $hooks = @(
        @('    for () in requests {', "    if !cfg!(test){tray::attach(&state);}`n    for () in requests {"),
        @("        let result = {`n            let mut c = core.lock()", "        let _reply = tray::Reply::begin();`n        let result = {`n            let mut c = core.lock()"),
        @("        Ok(r)`n    }`n    fn request", "        tray::changed();`n        Ok(r)`n    }`n    fn request"),
        @('        if let Err(e) = core.measured(stamp, start, cards) {', "        tray::sample(&cards);`n        if let Err(e) = core.measured(stamp, start, cards) {"),
        @("            return Err(e);`n        }`n    }`n    Err(io::Error::other(`"Planer beendet`"))",
          "            return Err(e);`n        }`n        tray::changed();`n    }`n    Err(io::Error::other(`"Planer beendet`"))")
    )
    foreach ($hook in $hooks) {
        $at = $code.IndexOf($hook[0], [StringComparison]::Ordinal)
        if ($at -lt 0 -or $at -ne $code.LastIndexOf($hook[0], [StringComparison]::Ordinal)) {
            throw "Uneindeutige Stelle in lib.rs: $($hook[0])"
        }
        $code = $code.Replace($hook[0], $hook[1])
    }
    [IO.File]::WriteAllText($lib, $code + "`nmod tray;`n", $utf8)
    foreach ($pair in @(@('tentakel/tests.rs','tray_tests.rs'), @('ledger/tentakel.rs','view.rs'))) {
        $more = [IO.File]::ReadAllText((Join-Path $TrayFolder $pair[1]), $utf8)
        [IO.File]::AppendAllText((Join-Path $src $pair[0]), "`n$more`n", $utf8)
    }
    [IO.File]::Copy((Join-Path $TrayFolder 'host.rs'), (Join-Path $src 'tray.rs'))
    foreach ($file in 'main.rs','update.rs','update.ps1','build-windows.ps1','VERSION') {
        [IO.File]::Copy((Join-Path $TrayFolder $file), (Join-Path $src $file), $true)
    }
    [void][IO.Directory]::CreateDirectory((Join-Path $work 'icons'))
    foreach ($file in 'tray.c','tray.rc','icons/100.ico','icons/101.ico','icons/102.ico','icons/103.ico','icons/104.ico') {
        [IO.File]::Copy((Join-Path $TrayFolder $file), (Join-Path $work $file))
    }
}

function Invoke-TrayCompiler([string]$work) {
    $locator = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (![IO.File]::Exists($locator)) { throw 'vswhere fehlt. Visual Studio Build Tools mit C++ und Windows SDK installieren.' }
    $vs = & $locator -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($LASTEXITCODE -ne 0 -or !$vs) { throw 'Keine Visual Studio C++ Build Tools fuer x64 gefunden.' }
    $dev = Join-Path $vs 'Common7\Tools\VsDevCmd.bat'
    if (![IO.File]::Exists($dev)) { throw 'VsDevCmd.bat fehlt.' }
    $cargo = (Get-Command cargo.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source

    # Die Visual-Studio-Umgebung gilt nur im Kindprozess. Pfade gelangen
    # ausschliesslich als Umgebungsvariablen in den festen Aufruf.
    $commands = @(
        'call "%GPU_VSDEV%" -no_logo -arch=x64 -host_arch=x64'
        'cd /d "%GPU_BUILD%"'
        'cl.exe /nologo /utf-8 /std:c11 /O2 /MD /c tray.c /Fotray.obj'
        'rc.exe /nologo /fo icons.res tray.rc'
        if ($Tests) { '"%GPU_CARGO%" test --locked --target x86_64-pc-windows-msvc --lib' }
        '"%GPU_CARGO%" rustc --locked --release --target x86_64-pc-windows-msvc --bin gpuschlopf -- -C "link-arg=%GPU_BUILD%\tray.obj" -C "link-arg=%GPU_BUILD%\icons.res" -C link-arg=shell32.lib -C link-arg=user32.lib -C link-arg=gdi32.lib -C link-arg=advapi32.lib -C link-arg=ole32.lib -C link-arg=kernel32.lib'
    )
    $si = [Diagnostics.ProcessStartInfo]::new()
    $si.FileName = Join-Path ([Environment]::SystemDirectory) 'cmd.exe'
    $si.Arguments = '/d /v:off /s /c "' + ($commands -join ' && ') + '"'
    $si.WorkingDirectory = $work
    $si.UseShellExecute = $false
    $si.CreateNoWindow = $true
    $si.RedirectStandardOutput = $true
    $si.RedirectStandardError = $true
    $si.EnvironmentVariables['VSCMD_START_DIR'] = $work
    $si.EnvironmentVariables['GPU_VSDEV'] = $dev
    $si.EnvironmentVariables['GPU_BUILD'] = $work
    $si.EnvironmentVariables['GPU_CARGO'] = $cargo
    $si.EnvironmentVariables['CARGO_TARGET_DIR'] = Join-Path $work 'target'
    $si.EnvironmentVariables['RUSTFLAGS'] = '-C target-cpu=native -C strip=symbols'
    $process = [Diagnostics.Process]::Start($si)
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        $errors = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "Tray-Bau fehlgeschlagen ($($process.ExitCode))`n$($output.Result)`n$($errors.Result)" }
        if ($Tests) { Write-Host $output.Result $errors.Result }
    } finally { $process.Dispose() }
}

$work = Join-Path ([IO.Path]::GetTempPath()) ('gpu-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($work)
try {
    Copy-TraySources $work
    Invoke-TrayCompiler $work
    $result = Join-Path $work 'target/x86_64-pc-windows-msvc/release/gpuschlopf.exe'
    [IO.File]::Copy($result, (Join-Path $TrayFolder 'GPUSchlopf-Tray.exe'), $true)
} finally {
    [IO.Directory]::Delete($work, $true)
}
