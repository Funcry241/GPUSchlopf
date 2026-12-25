# Windows x64, im Projektverzeichnis ausfuehren. Ohne GPU nur mit -NurBuild.
param([switch]$NurBuild, [switch]$Pgo)
$ErrorActionPreference = 'Stop'
if ($NurBuild -and $Pgo) { throw 'PGO erfordert echte Messungen.' }
if ($env:CARGO_ENCODED_RUSTFLAGS -or $env:RUSTFLAGS) { throw 'Bitte ohne eigene Rustflags starten.' }
$root = (Resolve-Path .).Path
$target = Join-Path $root 'target'
function Build-Variant($profile, $dir, [string[]]$flags) {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo +stable build --locked --profile $profile --target-dir $dir --bin gpuschlopf --example vergleich | Out-Host
    if ($LASTEXITCODE) { throw "Build $dir fehlgeschlagen" }
    $base = Join-Path $dir $profile
    & "$base\examples\vergleich.exe" | Out-Host
    if ($LASTEXITCODE) { throw "Leistungspruefung $base fehlgeschlagen" }
    return "$base\gpuschlopf.exe"
}
function Measure-Inventory($path) {
    $p = New-Object System.Diagnostics.Process
    $p.StartInfo.FileName = $path
    $p.StartInfo.Arguments = '--zeiten'
    $p.StartInfo.UseShellExecute = $false
    $p.StartInfo.RedirectStandardInput = $true
    $p.StartInfo.RedirectStandardOutput = $true
    $p.StartInfo.StandardOutputEncoding = [Text.Encoding]::UTF8
    try {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        [void]$p.Start()
        $peak = $null
        while ($null -ne ($line = $p.StandardOutput.ReadLine())) {
            if ($line.StartsWith('Gesamt ab main:')) {
                $clock.Stop()
                $peak = $p.PeakWorkingSet64
                break
            }
        }
        $p.StandardInput.Close()
        $p.WaitForExit()
        if ($p.ExitCode -or !$peak) { throw "Keine vollstaendige NVIDIA-Messung mit $path" }
        [pscustomobject]@{Ms=$clock.Elapsed.TotalMilliseconds; Bytes=$peak}
    } finally { $p.Dispose() }
}
try {
    rustc +stable -vV
    $native = @('-Ctarget-cpu=native')
    $builds = [ordered]@{}
    $builds['release'] = Build-Variant release $target @()
    $builds['tuned'] = Build-Variant tuned $target @()
    $builds['native'] = Build-Variant tuned "$target\native" $native
    if ($Pgo) {
        $hostTriple = ((rustc +stable -vV | Select-String '^host: ').Line -split ' ')[1]
        $prof = "$(rustc +stable --print sysroot)\lib\rustlib\$hostTriple\bin\llvm-profdata.exe"
        if (!(Test-Path $prof)) { throw 'rustup component add llvm-tools-preview --toolchain stable' }
        $dir = New-Item -ItemType Directory -Path "$target\pgo-$([guid]::NewGuid())"
        $raw = New-Item -ItemType Directory -Path "$dir\raw"
        $env:CARGO_ENCODED_RUSTFLAGS = ($native + "-Cprofile-generate=$raw") -join [char]31
        cargo +stable build --locked --profile tuned --target-dir "$dir\train" --bin gpuschlopf
        if ($LASTEXITCODE) { throw 'PGO-Trainingsbuild fehlgeschlagen' }
        1..5 | ForEach-Object { Measure-Inventory "$dir\train\tuned\gpuschlopf.exe" | Out-Null }
        & $prof merge -o "$dir\data.profdata" "$raw"
        if ($LASTEXITCODE) { throw 'PGO-Profile konnten nicht zusammengefuehrt werden' }
        $env:CARGO_ENCODED_RUSTFLAGS = ($native + "-Cprofile-use=$dir\data.profdata") -join [char]31
        cargo +stable build --locked --profile tuned --target-dir "$target\pgo" --bin gpuschlopf
        if ($LASTEXITCODE) { throw 'PGO-Build fehlgeschlagen' }
        $builds['pgo'] = "$target\pgo\tuned\gpuschlopf.exe"
    }
    foreach ($key in $builds.Keys) { Write-Host "$key $((Get-Item $builds[$key]).Length) Bytes" }
    if (!$NurBuild) {
        $names = @($builds.Keys)
        $samples = foreach ($i in 0..9) {
            for ($j=0; $j -lt $names.Count; $j++) {
                $key = $names[($i+$j)%$names.Count]
                $m = Measure-Inventory $builds[$key]
                if ($i -gt 0) { [pscustomobject]@{Profil=$key; Durchlauf=$i; Millisekunden=$m.Ms; PeakBytes=$m.Bytes} }
            }
        }
        $samples | Export-Csv "$target\vergleich.csv" -NoTypeInformation
        foreach ($key in $names) {
            $rows = @($samples | Where-Object Profil -eq $key | Sort-Object Millisekunden)
            Write-Host "$key Median $($rows[4].Millisekunden) ms, Peak $(($rows | Measure-Object PeakBytes -Maximum).Maximum) Bytes"
        }
    }
} finally { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue }
