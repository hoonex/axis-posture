# Run the Rust app with synthetic input only. No live camera or desktop events.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exe = (Resolve-Path -LiteralPath (Join-Path $root 'target\release\axis.exe')).Path
$cases = 'frame','small','pair','compare','pin','review','resume','end','bend','return'
foreach ($case in $cases) {
    $png = Join-Path $root "test-artifacts\capture-$case.png"
    $started = [DateTime]::UtcNow
    $process = Start-Process -FilePath $exe -ArgumentList "--capture-$case" -PassThru -WindowStyle Hidden
    if (!$process.WaitForExit(15000)) {
        $process.CloseMainWindow() | Out-Null
        throw "Window timed out for $case"
    }
    if ($process.ExitCode -ne 0) { throw "Native check failed for $case ($($process.ExitCode))" }
    $image = Get-Item -LiteralPath $png
    if ($image.LastWriteTimeUtc -lt $started -or $image.Length -lt 1024) {
        throw "Missing new screenshot for $case"
    }
    Write-Output "PASS $case"
}
