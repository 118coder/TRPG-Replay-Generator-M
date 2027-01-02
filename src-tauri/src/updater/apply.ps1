# Windows PowerShell 5.1. Only called for a verified plan staged next to the portable app.
param([int]$HostPid, [switch]$NoRestart)
$ErrorActionPreference = 'Stop'
$work = [IO.Path]::GetFullPath($PSScriptRoot)
$root = [IO.Directory]::GetParent($work).FullName
if ([IO.Path]::GetFileName($work) -notmatch '^\.mw-update-[0-9]+-[0-9]+$') { throw '更新目录错误' }
$plan = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $work 'plan.json') | ConvertFrom-Json
$next = Join-Path $work 'next'
$backup = Join-Path $work 'backup'
$done = New-Object System.Collections.ArrayList
$gate = $null
$failed = $false
function Get-UpdateHash([string]$path) {
    if (![IO.File]::Exists($path)) { return '' }
    $stream = [IO.File]::OpenRead($path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') }
    finally { $sha.Dispose(); $stream.Dispose() }
}
function Get-ManagedPath([string]$name) {
    if ($name -match '[\\:*?"<>|]' -or $name -match '(^|/)\.{1,2}(/|$)' -or
        ($name -ne $plan.exe -and $name -notin @('ffmpeg.exe','ffprobe.exe','FFMPEG-LICENSE.txt') -and !$name.StartsWith('frontend/'))) {
        throw '更新清单包含无关路径'
    }
    $path = $root
    foreach ($part in $name.Split('/')) {
        $path = [IO.Path]::Combine($path, $part)
        if ((Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "路径已改变 $name"
        }
    }
    return $path
}
if ($plan.exe -notmatch '^[^\\/:*?"<>|]+\.exe$') { throw '程序名不正确' }
$exe = Get-ManagedPath $plan.exe
if ($HostPid -gt 0) {
    $hostProcess = Get-Process -Id $HostPid -ErrorAction SilentlyContinue
    if ($hostProcess -and !$hostProcess.WaitForExit(30000)) { throw '程序仍未退出，已取消更新' }
}
try {
    # While the gate is open exclusively, no other instance can start using a partial build.
    $gate = [IO.File]::Open((Join-Path $root '.mw-runtime.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    foreach ($op in $plan.files) {
        $dst = Get-ManagedPath $op.name
        $src = Join-Path $next $op.name
        $bak = Join-Path $backup $op.name
        if ((Get-UpdateHash $dst) -ne [string]$op.old) { throw "原文件已改变 $($op.name)" }
        if ($op.new -and (Get-UpdateHash $src) -ne $op.new) { throw "暂存文件已改变 $($op.name)" }
        if ($op.old) {
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($bak)) | Out-Null
            [IO.File]::Move($dst, $bak)
        }
        $entry = @{dst=$dst;src=$src;bak=$bak;installed=$false}
        [void]$done.Add($entry)
        if ($op.new) {
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dst)) | Out-Null
            [IO.File]::Move($src, $dst)
            $entry.installed = $true
        }
    }
    [IO.File]::WriteAllText((Join-Path $work 'complete'), 'ok')
} catch {
    $failed = $true
    $message = $_.Exception.Message
    $restored = $true
    for ($i=$done.Count-1; $i -ge 0; $i--) {
        $entry=$done[$i]
        try {
            if ($entry.installed) { [IO.File]::Move($entry.dst, $entry.src) }
            if ([IO.File]::Exists($entry.bak)) { [IO.File]::Move($entry.bak, $entry.dst) }
        } catch { $restored=$false; $message += ' ' + $_.Exception.Message }
    }
    if ($restored) {
        [IO.File]::WriteAllText((Join-Path $work 'complete'), 'rolled back')
        $message = '已保留原版本。请关闭其他回声工坊：M 窗口后重试。' + $message
    } else {
        $message = "还原未完成，请保留备份目录 $backup 。" + $message
    }
    [IO.File]::WriteAllText((Join-Path $work 'error.txt'), $message)
    if (!$NoRestart) { Add-Type -AssemblyName System.Windows.Forms; [void][Windows.Forms.MessageBox]::Show($message,'回声工坊：M 更新失败') }
    if (!$restored) { throw $message }
} finally {
    if ($gate) { $gate.Dispose() }
}
if (!$NoRestart) { Start-Process -FilePath $exe -WorkingDirectory $root }
if ($failed) { exit 1 }
