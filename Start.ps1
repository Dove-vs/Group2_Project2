param([switch]$Demo, [switch]$Rebuild)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$savedAddress = $env:FINANCE_ADDRESS
$financeServer = $null
$readyFile = [IO.Path]::GetTempFileName()
try {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $bin = Join-Path $target 'desktop'
    $server = Join-Path $bin 'server.exe'
    $desktop = Join-Path $bin 'desktop.exe'
    $inputs = @(Get-ChildItem src -Recurse -File) + @(Get-Item Cargo.toml,Cargo.lock)
    $newest = ($inputs | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1).LastWriteTimeUtc
    $binaries = @(Get-Item $desktop,$server -ErrorAction SilentlyContinue)
    if ($Rebuild -or $binaries.Count -ne 2 -or @($binaries | Where-Object LastWriteTimeUtc -lt $newest).Count) {
        cargo build --locked --profile desktop --bins
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    }
    $modeArgs = @{}
    if ($Demo) { $modeArgs.ArgumentList = '--demo' }
    if (!$env:FINANCE_ADDRESS) { $env:FINANCE_ADDRESS = '127.0.0.1:0' }
    $financeServer = Start-Process -FilePath $server -WindowStyle Hidden @modeArgs -PassThru -RedirectStandardOutput $readyFile
    $ready = $false
    for ($attempt = 0; $attempt -lt 60; $attempt++) {
        if ($financeServer.HasExited) { throw 'Finance API exited. Check the database location and port.' }
        $line = Get-Content -LiteralPath $readyFile -First 1
        if ($line -match '^Finance API listening on http://(.+)/api$') {
            $env:FINANCE_ADDRESS = $Matches[1]
            try { $null = Invoke-RestMethod "http://$env:FINANCE_ADDRESS/api/accounts" -TimeoutSec 1; $ready = $true; break } catch {}
        }
        Start-Sleep -Milliseconds 150
    }
    if (!$ready) { throw 'Finance API did not become ready.' }
    $window = Start-Process -FilePath $desktop @modeArgs -PassThru
    $window.WaitForExit()
    if ($window.ExitCode -ne 0) { throw "Desktop exited with code $($window.ExitCode)." }
} finally {
    if ($financeServer -and !$financeServer.HasExited) { Stop-Process -Id $financeServer.Id }
    Remove-Item -LiteralPath $readyFile -ErrorAction SilentlyContinue
    $env:FINANCE_ADDRESS = $savedAddress
    Pop-Location
}
