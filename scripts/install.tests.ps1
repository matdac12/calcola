# Runs install.ps1 for real, but only inside a temporary folder: the install
# folder, the Start menu and %APPDATA% (where calcola keeps the sheet) are all
# there. Needs a built exe (cargo build --release). Run it in either shell:
#   powershell -ExecutionPolicy Bypass -File scripts\install.tests.ps1
#   pwsh -File scripts\install.tests.ps1
$ErrorActionPreference = 'Stop'

$built = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\release\calcola.exe'
if (-not (Test-Path -LiteralPath $built)) { throw "Build first: $built is missing" }
$shell = (Get-Process -Id $PID).Path

$temp = Join-Path $env:TEMP "calcola-install-test-$PID"
$temp = (New-Item -ItemType Directory -Path $temp).FullName
# An unzipped release.
$release = Join-Path $temp 'release'
$dir = Join-Path $temp 'Programs\calcola'
$menu = Join-Path $temp 'menu'
$exe = Join-Path $dir 'calcola.exe'
$link = Join-Path $menu 'calcola.lnk'
New-Item -ItemType Directory -Path $release | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'install.ps1'), $built -Destination $release

$appData = $env:APPDATA
$env:APPDATA = Join-Path $temp 'appdata'
$data = Join-Path $env:APPDATA 'calcola'
New-Item -ItemType Directory -Path $data | Out-Null
$sheet = Join-Path $data 'sheet.txt'
Set-Content -LiteralPath $sheet -Value 'Rent: 800' -Encoding ascii

$failures = 0
function Check([string] $Name, [bool] $Ok) {
    if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name"; $script:failures++ }
}

# Runs the release's install.ps1 in its own shell, as a person would.
function Invoke-Install([string[]] $Extra = @()) {
    $script:output = & $shell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $release 'install.ps1') `
        -Destination $dir -StartMenu $menu @Extra | Out-String
    Write-Host $script:output
    $LASTEXITCODE
}

# Starts the installed calcola and waits for its window.
function Start-Calcola {
    $process = Start-Process -FilePath $exe -PassThru
    $script:started += $process
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    while ($process.MainWindowHandle -eq [IntPtr]::Zero) {
        if ($process.HasExited -or [DateTime]::UtcNow -ge $deadline) { throw 'calcola showed no window' }
        Start-Sleep -Milliseconds 100
        $process.Refresh()
    }
    $process
}

$started = @()
try {
    Check 'install succeeds' ((Invoke-Install) -eq 0)
    Check 'the exe is in place' (Test-Path -LiteralPath $exe)
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    Check 'the Start menu entry points to it' ((Test-Path -LiteralPath $link) -and $shortcut.TargetPath -eq $exe)

    # calcola writes window.txt only when its window closes normally.
    $place = Join-Path $data 'window.txt'
    $first = Start-Calcola
    Check 'update over a running calcola succeeds' ((Invoke-Install) -eq 0)
    Check 'the running calcola has exited' ($first.HasExited)
    Check 'it closed normally, not killed' (Test-Path -LiteralPath $place)

    Remove-Item -LiteralPath $place -Force
    $second = Start-Calcola
    Check 'uninstall succeeds' ((Invoke-Install '-Uninstall') -eq 0)
    Check 'uninstall closed it normally' ($second.HasExited -and (Test-Path -LiteralPath $place))
    Check 'the exe, its folder and the Start menu entry are gone' (
        -not (Test-Path -LiteralPath $dir) -and -not (Test-Path -LiteralPath $link))
    Check 'the sheet is kept' ((Get-Content -LiteralPath $sheet) -eq 'Rent: 800')
    Check 'uninstall says where the sheet is' ($output.Contains($data))

    # Something that will not close: a console program named calcola.exe, which
    # has no window of its own to close.
    New-Item -ItemType Directory -Path $dir | Out-Null
    Copy-Item -LiteralPath $env:ComSpec -Destination $exe
    $stubborn = Start-Process -FilePath $exe -ArgumentList '/c', 'pause' -WindowStyle Hidden -PassThru
    $started += $stubborn
    $before = (Get-FileHash -LiteralPath $exe).Hash
    Check 'install fails while calcola does not close' ((Invoke-Install '-CloseSeconds', '2') -ne 0)
    Check 'it is not killed' (-not $stubborn.HasExited)
    Check 'and not overwritten' ((Get-FileHash -LiteralPath $exe).Hash -eq $before)
} finally {
    # Only the processes started here.
    foreach ($process in $started) {
        if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
    }
    $env:APPDATA = $appData
    Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failures -gt 0) {
    Write-Host "$failures check(s) failed."
    exit 1
}
Write-Host 'All checks passed.'
exit 0
