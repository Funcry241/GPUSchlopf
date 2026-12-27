# Lokal, ohne Internet, echten Dienst, Registry oder GPU.
. (Join-Path $PSScriptRoot 'update.ps1')
function Assert-True([bool]$Value, [string]$Case) { if (!$Value) { throw $Case } }
function Expect-Error([scriptblock]$Action, [string]$Case) {
    try { $null = & $Action } catch { return }
    throw $Case
}
$headId = 'c' * 40
$remote = '1.10.0'
$branch = 'refs/heads/main'
$checks = @('windows','tray') | ForEach-Object {
    @{ path=('.github/workflows/' + $_ + '.yml'); head_sha=$headId; event='push'; head_branch='main'
       head_repository=@{full_name=$repo}; status='completed'; conclusion='success' }
}
function Read-GitHub([string]$Resource) {
    if ($Resource -ceq 'git/ref/heads/main') {
        return @{ ref=$branch; object=@{type='commit';sha=$headId} }
    }
    if ($Resource -ceq ('contents/Tray/VERSION?ref=' + $headId)) {
        return @{ type='file'; encoding='base64'; size=$remote.Length; content=[Convert]::ToBase64String([Text.Encoding]::ASCII.GetBytes($remote)) }
    }
    if ($Resource -ceq ('actions/runs?event=push&head_sha=' + $headId + '&branch=main&per_page=20')) {
        return @{workflow_runs=$script:checks}
    }
    throw 'Unerwarteter Abruf'
}

$asset = Get-TrayUpdate '1.9.9'
Assert-True ($asset.Version -ceq '1.10.0' -and $asset.Commit -ceq $headId) 'Numerischer Vergleich'
Assert-True ($null -eq (Get-TrayUpdate '1.10.0')) 'Keine Wiederholung'
Assert-True ($null -eq (Get-TrayUpdate '2.0.0')) 'Kein Rueckschritt'
$remote = '1.11.0-dev'
Expect-Error { Get-TrayUpdate '1.0.0' } 'Keine Vorabversion'
$remote = '1.10.0'
$branch = 'refs/heads/test'
Expect-Error { Get-TrayUpdate '1.0.0' } 'Falscher Zweig'
$branch = 'refs/heads/main'
foreach ($field in @('head_sha','event','head_branch','status','conclusion')) {
    $old = $checks[1][$field]
    $checks[1][$field] = 'falsch'
    Expect-Error { Get-TrayUpdate '1.0.0' } $field
    $checks[1][$field] = $old
}
$checks[0].head_repository.full_name = 'fremd'
Expect-Error { Get-TrayUpdate '1.0.0' } 'Fremder Lauf'
$checks[0].head_repository.full_name = $repo
$both = $checks
$checks = @($both[0])
Expect-Error { Get-TrayUpdate '1.0.0' } 'Nur ein Lauf'
$checks = $both

$image = [byte[]]::new(512)
$image[0]=77; $image[1]=90; $image[60]=128; $image[128]=80; $image[129]=69
$image[132]=100; $image[133]=134; $image[220]=2
$asset.Size=$image.Length
$asset.Sha=Get-Digest $image
Assert-True (Test-TrayImage $image $asset) 'Gueltiges PE'
$image[511]=1
Assert-True (!(Test-TrayImage $image $asset)) 'Geaenderte Nutzdaten'
$image[511]=0
$image[220]=3
$asset.Sha=Get-Digest $image
Assert-True (!(Test-TrayImage $image $asset)) 'Konsole'
$image[220]=2
$asset.Sha=Get-Digest $image

$dir = Join-Path ([IO.Path]::GetTempPath()) ('Tray Test ' + [Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($dir)
$path = Join-Path $dir 'Tray.exe'
$next = Join-Path $dir 'Neu.exe'
[IO.File]::WriteAllText($path,'Alt')
$original = Get-Digest ([IO.File]::ReadAllBytes($path))
$starts = @()
$fail = $false
function Start-TrayImage([string]$Path, [string]$Mode) {
    $script:starts += $Mode
    $p = [pscustomobject]@{ HasExited=$script:fail; ExitCode=1; StandardOutput=[IO.StringReader]::new('1.10.0') }
    if ($Mode -eq '--tray-version') { $p.HasExited=$true; $p.ExitCode=0 }
    $p | Add-Member ScriptMethod WaitForExit { param($ms) return $this.HasExited }
    return $p
}
function Build-TrayImage($Asset) { return ,$script:image }
$oldReader = [Console]::In
$oldWriter = [Console]::Out
$oldPath = $env:GPU_TRAY_PATH
$oldVersion = $env:GPU_TRAY_VERSION
$oldPid = $env:GPU_TRAY_PID
$oldBusy = $env:GPU_TRAY_BUSY
try {
    $env:GPU_TRAY_PATH=$path; $env:GPU_TRAY_VERSION='1.1.0'; $env:GPU_TRAY_PID=[string]$PID
    $env:GPU_TRAY_BUSY='1'
    $writer = [IO.StringWriter]::new()
    [Console]::SetOut($writer)
    [Console]::SetIn([IO.StringReader]::new(''))
    Invoke-TrayUpdate
    Assert-True ($writer.ToString().Trim() -ceq 'BUSY' -and $starts.Count -eq 0) 'Warten vor Bau'
    $env:GPU_TRAY_BUSY='0'
    $null = $writer.GetStringBuilder().Clear()
    Invoke-TrayUpdate
    Assert-True ($writer.ToString().Trim() -ceq 'READY' -and $starts.Count -eq 1 -and $starts[0] -ceq '--tray-version') 'Keine Zusage'
    Assert-True ([IO.File]::ReadAllText($path) -ceq 'Alt' -and [IO.Directory]::GetFiles($dir).Length -eq 1) 'Abbruch raeumt auf'
    [IO.File]::WriteAllText($next,'Defekt')
    Expect-Error { Install-TrayImage $path $next $asset $original } 'Beschaedigte Datei'
    Assert-True ([IO.File]::ReadAllText($path) -ceq 'Alt' -and $starts[-1] -ceq '') 'Original wieder gestartet'
    [IO.File]::WriteAllBytes($next,$image)
    $fail=$true
    Expect-Error { Install-TrayImage $path $next $asset $original } 'Startfehler'
    Assert-True ([IO.File]::ReadAllText($path) -ceq 'Alt' -and $starts[-2] -ceq '--nach-update' -and $starts[-1] -ceq '') 'Rueckfall'
    Assert-True ([IO.File]::ReadAllText($path + '.abgelehnt') -ceq $headId) 'Sperre nach Fehlstart'
    Expect-Error { Invoke-TrayUpdate } 'Fehlstart nicht wiederholen'
    [IO.File]::WriteAllBytes($next,$image)
    $fail=$false
    Install-TrayImage $path $next $asset $original
    Assert-True ((Get-Digest ([IO.File]::ReadAllBytes($path))) -ceq $asset.Sha -and [IO.File]::ReadAllText($path + '.vorher') -ceq 'Alt') 'Wechsel mit Sicherung'
} finally {
    [Console]::SetIn($oldReader)
    [Console]::SetOut($oldWriter)
    $env:GPU_TRAY_PATH=$oldPath; $env:GPU_TRAY_VERSION=$oldVersion; $env:GPU_TRAY_PID=$oldPid; $env:GPU_TRAY_BUSY=$oldBusy
    Remove-Item -Recurse -Force -LiteralPath $dir
}
Write-Output 'Tray-Updates OK'
