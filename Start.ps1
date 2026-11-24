$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$financeServer = $null
try {
    cargo build --locked --bins
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    $financeAddress = if ($env:FINANCE_ADDRESS) { $env:FINANCE_ADDRESS } else { '127.0.0.1:3802' }
    $financeApi = "http://$financeAddress/api/accounts"
    $financeServer = Start-Process -FilePath "$PSScriptRoot/target/debug/server.exe" -WindowStyle Hidden -PassThru
    $financeReady = $false
    for ($attempt = 0; $attempt -lt 40; $attempt++) {
        if ($financeServer.HasExited) { throw 'Finance API exited. Check the address or run server.exe directly for diagnostics.' }
        try {
            $null = Invoke-RestMethod -Uri $financeApi -TimeoutSec 1
            if (!$financeServer.HasExited) { $financeReady = $true }
            break
        } catch {
            Start-Sleep -Milliseconds 250
        }
    }
    if (!$financeReady) { throw 'Finance API did not become ready.' }
    $financeDesktop = Start-Process -FilePath "$PSScriptRoot/target/debug/desktop.exe" -PassThru
    $financeDesktop.WaitForExit()
    if ($financeDesktop.ExitCode -ne 0) { throw "Desktop exited with code $($financeDesktop.ExitCode)." }
} finally {
    if ($financeServer -and !$financeServer.HasExited) { Stop-Process -Id $financeServer.Id }
    Pop-Location
}
