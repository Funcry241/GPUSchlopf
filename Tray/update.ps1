# Im Tray eingebettet. Nur neuer Quellstand aus dem festen Repository,
# nur nach beiden erfolgreichen Windows-Pruefungen des exakten main-Commits.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3
$repo = 'Funcry241/GpuSchlopf'

function Read-GitHub([string]$Resource) {
    $request = [Net.HttpWebRequest]::Create('https://api.github.com/repos/' + $repo + '/' + $Resource)
    $request.UserAgent = 'GPUSchlopf-Tray'
    $request.AllowAutoRedirect = $false
    $request.Timeout = 12000
    $request.ReadWriteTimeout = 12000
    $response = $request.GetResponse()
    try {
        if ([int]$response.StatusCode -ne 200 -or $response.ContentLength -gt 1MB) { throw 'HTTP' }
        $stream = $response.GetResponseStream()
        $data = [IO.MemoryStream]::new()
        try {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $buffer = [byte[]]::new(32768)
            while (($n = $stream.Read($buffer,0,$buffer.Length)) -gt 0) {
                if ($data.Length + $n -gt 1MB -or $clock.Elapsed.TotalSeconds -gt 30) { throw 'Grenze' }
                $data.Write($buffer,0,$n)
            }
            return [Text.Encoding]::UTF8.GetString($data.ToArray()) | ConvertFrom-Json
        } finally { $data.Dispose(); $stream.Dispose() }
    } finally { $response.Dispose() }
}

function Get-MainCommit {
    $main = Read-GitHub 'git/ref/heads/main'
    if ($main.ref -cne 'refs/heads/main' -or $main.object.type -cne 'commit' -or
        $main.object.sha -cnotmatch '^[0-9a-f]{40}\z') { throw 'Kein main-Commit' }
    return $main.object.sha
}

function Get-TrayUpdate([string]$LocalVersion) {
    $head = Get-MainCommit
    # Der bisherige r21-Stand hat noch keine Versionsdatei.
    if ($head -ceq '9cf7da2acc559b9910b552074b0f72333640e378') { return }
    $file = Read-GitHub ('contents/Tray/VERSION?ref=' + $head)
    if ($file.type -cne 'file' -or $file.encoding -cne 'base64' -or $file.size -gt 32) { throw 'Versionsdatei' }
    $version = [Text.Encoding]::ASCII.GetString([Convert]::FromBase64String($file.content)).Trim()
    if ($version -cnotmatch '^(?:0|[1-9][0-9]{0,4})(?:\.(?:0|[1-9][0-9]{0,4})){2}\z') { throw 'Versionsformat' }
    if ([version]$version -le [version]$LocalVersion) { return }
    $runs = Read-GitHub ('actions/runs?event=push&head_sha=' + $head + '&branch=main&per_page=20')
    foreach ($path in '.github/workflows/windows.yml','.github/workflows/tray.yml') {
        $checks = @($runs.workflow_runs | Where-Object {
            $_.path -ceq $path -and $_.head_sha -ceq $head -and $_.head_branch -ceq 'main' -and
            $_.event -ceq 'push' -and $_.head_repository.full_name -ceq $repo
        })
        if ($checks.Count -ne 1 -or $checks[0].status -cne 'completed' -or $checks[0].conclusion -cne 'success') {
            throw 'Windows-Pruefungen fehlen'
        }
    }
    return @{ Version=$version; Commit=$head }
}

function Build-TrayImage($Asset) {
    $src = Join-Path ([IO.Path]::GetTempPath()) ('GPUSchlopf-' + [Guid]::NewGuid().ToString('N'))
    $null = New-Item -ItemType Directory -Path $src -ErrorAction Stop
    try {
        $git = (Get-Command git.exe -CommandType Application | Select-Object -First 1).Source
        $env:GIT_TERMINAL_PROMPT = '0'
        $env:GCM_INTERACTIVE = 'Never'
        $url = 'https://github.com/' + $repo + '.git'
        $null = & $git -C $src init -q
        if ($LASTEXITCODE) { throw 'Git init' }
        $null = & $git -C $src -c credential.helper= -c http.followRedirects=false -c http.sslVerify=true -c http.lowSpeedTime=45 -c http.lowSpeedLimit=100 fetch -q --depth=1 --no-tags $url refs/heads/main
        if ($LASTEXITCODE) { throw 'Git fetch' }
        $fetched = & $git -C $src rev-parse --verify FETCH_HEAD
        if ($LASTEXITCODE -or $fetched -cne $Asset.Commit) { throw 'main hat sich geaendert' }
        $null = & $git -C $src -c core.autocrlf=false checkout --detach -q $fetched
        if ($LASTEXITCODE -or [IO.File]::ReadAllText((Join-Path $src 'Tray/VERSION')).Trim() -cne $Asset.Version) { throw 'Quellstand' }
        $manifest = Get-Digest ([IO.File]::ReadAllBytes((Join-Path $src 'Tray/r21.sha256')))
        if ($manifest -cne '1278f6438d194247e98611965819838662af0dc33b7d38074cbb61b0eb8162b0') { throw 'Geaenderter r21-Kern' }
        Invoke-LocalBuild -TrayFolder (Join-Path $src 'Tray') *> $null
        $image = Join-Path $src 'Tray/GPUSchlopf-Tray.exe'
        if ((Get-Item -LiteralPath $image).Length -gt 16MB) { throw 'Dateigroesse' }
        return ,([IO.File]::ReadAllBytes($image))
    } finally {
        Remove-Item -LiteralPath $src -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Get-Digest([byte[]]$Bytes) {
    $hash = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($hash.ComputeHash($Bytes)).Replace('-','').ToLowerInvariant() }
    finally { $hash.Dispose() }
}

function Test-TrayImage([byte[]]$Bytes, $Asset) {
    if ($Bytes.Length -ne $Asset.Size -or $Bytes.Length -lt 512 -or $Bytes[0] -ne 77 -or $Bytes[1] -ne 90) { return $false }
    $pe = [BitConverter]::ToUInt32($Bytes,60)
    if ($pe -gt $Bytes.Length - 96 -or [BitConverter]::ToUInt32($Bytes,$pe) -ne 17744 -or
        [BitConverter]::ToUInt16($Bytes,$pe+4) -ne 34404 -or [BitConverter]::ToUInt16($Bytes,$pe+92) -ne 2) { return $false }
    return (Get-Digest $Bytes) -ceq $Asset.Sha
}

function Start-TrayImage([string]$Path, [string]$Mode) {
    $si = [Diagnostics.ProcessStartInfo]::new()
    $si.FileName = $Path
    $si.WorkingDirectory = [IO.Path]::GetDirectoryName($Path)
    $si.Arguments = $Mode
    $si.UseShellExecute = $false
    $si.CreateNoWindow = $true
    $si.RedirectStandardOutput = ($Mode -eq '--tray-version')
    return [Diagnostics.Process]::Start($si)
}

function Install-TrayImage([string]$Path,[string]$Candidate,$Asset,[string]$Original) {
    $backup = $Path + '.vorher'
    $rejected = $Path + '.abgelehnt'
    $replaced = $false
    try {
        if ((Get-Digest ([IO.File]::ReadAllBytes($Path))) -cne $Original) { return }
        if (!(Test-TrayImage ([IO.File]::ReadAllBytes($Candidate)) $Asset)) { throw 'Geaenderte Datei' }
        [IO.File]::Replace($Candidate,$Path,$backup)
        $replaced = $true
        $trial = Start-TrayImage $Path '--nach-update'
        if (!$trial.WaitForExit(30000) -or $trial.ExitCode -eq 0) { return }
        throw 'Start fehlgeschlagen'
    } catch {
        # Niemals einen laufenden Prozess zum Zweck des Updates beenden.
        if ($replaced) {
            if ($null -ne (Get-Variable -Name trial -ErrorAction SilentlyContinue) -and $trial -and !$trial.HasExited) { return }
            if ((Get-Digest ([IO.File]::ReadAllBytes($backup))) -cne $Original) { throw 'Sicherung' }
            [IO.File]::Replace($backup,$Path,$Path + '.fehlstart')
            try { [IO.File]::WriteAllText($rejected,$Asset.Commit) } catch {}
        }
        if ((Get-Digest ([IO.File]::ReadAllBytes($Path))) -ceq $Original) {
            $null = Start-TrayImage $Path ''
        }
        throw
    }
}

function Invoke-TrayUpdate {
    $path = $env:GPU_TRAY_PATH
    $parent = [Diagnostics.Process]::GetProcessById([int]$env:GPU_TRAY_PID)
    $null = $parent.Handle
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $asset = Get-TrayUpdate $env:GPU_TRAY_VERSION
    if (!$asset) { [Console]::WriteLine('CURRENT'); return }
    if ($env:GPU_TRAY_BUSY -eq '1') { [Console]::WriteLine('BUSY'); return }
    $rejected = $path + '.abgelehnt'
    if ([IO.File]::Exists($rejected) -and [IO.File]::ReadAllText($rejected) -ceq $asset.Commit) { throw 'Nach Fehlstart gesperrt' }
    $original = Get-Digest ([IO.File]::ReadAllBytes($path))
    try { $bytes = Build-TrayImage $asset } catch { [Console]::WriteLine('BUILD'); throw }
    $asset.Size = $bytes.Length
    $asset.Sha = Get-Digest $bytes
    if (!(Test-TrayImage $bytes $asset)) { throw 'Kein Windows-x64-Tray' }
    $candidate = $path + '.' + [Guid]::NewGuid().ToString('N') + '.exe'
    try {
        $file = [IO.File]::Open($candidate,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try { $file.Write($bytes,0,$bytes.Length); $file.Flush($true) } finally { $file.Dispose() }
        $test = Start-TrayImage $candidate '--tray-version'
        if (!$test.WaitForExit(10000) -or $test.ExitCode -ne 0 -or $test.StandardOutput.ReadToEnd().Trim() -cne $asset.Version) { throw 'Versionsprobe' }
        if ((Get-MainCommit) -cne $asset.Commit -or $parent.HasExited) { return }
        [Console]::WriteLine('READY')
        [Console]::Out.Flush()
        if ([Console]::ReadLine() -cne 'GO' -or !$parent.WaitForExit(30000)) { return }
        Install-TrayImage $path $candidate $asset $original
    } finally { if ([IO.File]::Exists($candidate)) { [IO.File]::Delete($candidate) } }
}

if ($MyInvocation.InvocationName -ne '.') {
    try { Invoke-TrayUpdate } catch {
        if ($_.Exception.Message -ceq 'Windows-Pruefungen fehlen') { [Console]::WriteLine('CHECKS') }
        exit 1
    }
}
