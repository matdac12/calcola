# Installs, updates or removes calcola for the current user. No admin rights.
#   install or update: run it again with a newer calcola
#   uninstall:         install.ps1 -Uninstall
# A calcola.exe next to this script (an unzipped release) is installed as is.
# Without one (a source checkout) it is built with cargo first.
# The sheet in %APPDATA%\calcola is never touched.
[CmdletBinding()]
param(
    [switch]$Uninstall,
    [string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\calcola'),
    # Where the Start menu entry goes.
    [string]$StartMenu = [Environment]::GetFolderPath('Programs'),
    # How long to wait for a running calcola to close.
    [int]$CloseSeconds = 10
)
$ErrorActionPreference = 'Stop'

$dir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
$exe = Join-Path $dir 'calcola.exe'
$link = Join-Path $StartMenu 'calcola.lnk'

# The long form of a path, so that a short 8.3 name still matches.
function Get-LongPath([string] $Path) {
    $item = Get-Item -LiteralPath $Path -ErrorAction SilentlyContinue
    if ($item) { $item.FullName } else { $Path }
}

# The calcolas of this sign-in that run from the installed exe. One whose path
# Windows will not tell (run as administrator) counts too.
function Get-Installed {
    $session = (Get-Process -Id $PID).SessionId
    $target = Get-LongPath $exe
    Get-Process -Name 'calcola' -ErrorAction SilentlyContinue | Where-Object {
        $_.SessionId -eq $session -and (-not $_.Path -or (Get-LongPath $_.Path) -eq $target)
    }
}

# Ends calcola so that it saves its text. It is never killed.
#
# `calcola.exe quit` ends a calcola even when it is hidden in the tray, and
# returns once it is gone or has refused. Version 0.1.0 does not know `quit` (it
# only comes to the front) and ends when its window is closed.
function Close-Calcola {
    $running = @(Get-Installed)
    if ($running.Count -eq 0) { return }
    $deadline = [DateTime]::UtcNow.AddSeconds($CloseSeconds)
    $quit = $null
    if (Test-Path -LiteralPath $exe) {
        $quit = Start-Process -FilePath $exe -ArgumentList 'quit' -PassThru
        $null = $quit.WaitForExit($CloseSeconds * 1000)
    }
    $asked = @{}
    while ($true) {
        $running = @(Get-Installed)
        if ($running.Count -eq 0) { return }
        if ([DateTime]::UtcNow -ge $deadline) {
            $ids = @($running.Id | Where-Object { -not $quit -or $_ -ne $quit.Id })
            throw "calcola is still running (PID $($ids -join ', ')). Close it, then run this script again."
        }
        # Not while `quit` is still waiting for calcola's answer.
        if (-not $quit -or $quit.HasExited) {
            foreach ($process in $running) {
                # Asked once: asking again would repeat calcola's own question.
                if (-not $asked[$process.Id]) { $asked[$process.Id] = $process.CloseMainWindow() }
            }
        }
        Start-Sleep -Milliseconds 100
    }
}

if ($Uninstall) {
    Close-Calcola
    foreach ($file in $link, $exe) {
        if (Test-Path -LiteralPath $file) {
            Remove-Item -LiteralPath $file -Force
            Write-Host "Removed $file"
        }
    }
    if ((Test-Path -LiteralPath $dir) -and -not (Get-ChildItem -LiteralPath $dir -Force)) {
        Remove-Item -LiteralPath $dir
    }
    Write-Host "Your sheet is kept in $(Join-Path $env:APPDATA 'calcola'). Delete that folder if you no longer want it."
    return
}

$source = Join-Path $PSScriptRoot 'calcola.exe'
if (-not (Test-Path -LiteralPath $source)) {
    $repo = Split-Path -Parent $PSScriptRoot
    if (-not $repo -or -not (Test-Path -LiteralPath (Join-Path $repo 'Cargo.toml'))) {
        throw "There is no calcola.exe next to this script and no source to build it from. Unzip the whole release first."
    }
    Write-Host 'Building (release)...'
    Push-Location $repo
    try {
        cargo build --release --locked
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
    } finally { Pop-Location }
    $source = Join-Path $repo 'target\release\calcola.exe'
}

Close-Calcola
New-Item -ItemType Directory -Force -Path $dir, $StartMenu | Out-Null
Copy-Item -LiteralPath $source -Destination $exe -Force
# A downloaded exe is marked as coming from the internet; the copy need not be.
Unblock-File -LiteralPath $exe -ErrorAction SilentlyContinue

$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $dir
$shortcut.Save()

Write-Host "Installed $exe"
Write-Host 'Start it from the Start menu: calcola.'
