# Regenerates assets/calcola.ico from the icon drawings.
#
#   pwsh -File scripts/make-icon.ps1
#
# Windows only. Chrome or Edge rasterises the SVGs and .NET packs them.
# assets/calcola.svg is the drawing; assets/calcola-small.svg is the variant
# used at 16, 20 and 24 px.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$Sizes = 16, 20, 24, 32, 48, 256
$Assets = Join-Path (Split-Path -Parent $PSScriptRoot) 'assets'

$Browser = @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $Browser) { throw 'No Chrome or Edge found; one of them is needed to rasterise the SVGs.' }

function Render-Svg([string]$SvgPath, [int]$Size, [string]$Work) {
    $svg = Get-Content -LiteralPath $SvgPath -Raw
    $page = Join-Path $Work "$Size.html"
    Set-Content -LiteralPath $page -Encoding UTF8 -Value @"
<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;background:transparent;overflow:hidden}
svg{display:block;width:${Size}px;height:${Size}px}
</style></head><body>$svg</body></html>
"@
    # A fixed 512x512 window, cropped afterwards: Chrome clamps a smaller one,
    # which shifts the drawing.
    $shot = Join-Path $Work "$Size-shot.png"
    Start-Process -FilePath $Browser -Wait -ArgumentList @(
        '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run',
        '--no-default-browser-check', '--force-device-scale-factor=1',
        '--default-background-color=00000000', '--window-size=512,512',
        "--user-data-dir=`"$(Join-Path $Work 'profile')`"",
        "--screenshot=`"$shot`"",
        "`"$(([uri]$page).AbsoluteUri)`""
    )
    # Some builds detach before the file lands.
    $deadline = (Get-Date).AddSeconds(10)
    while (-not (Test-Path -LiteralPath $shot) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 100
    }
    $bitmap = [System.Drawing.Bitmap]::FromFile($shot)
    try {
        $crop = $bitmap.Clone(
            [System.Drawing.Rectangle]::new(0, 0, $Size, $Size),
            [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $png = [System.IO.MemoryStream]::new()
            $crop.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
            return , $png.ToArray()
        }
        finally { $crop.Dispose() }
    }
    finally { $bitmap.Dispose() }
}

$work = Join-Path $env:TEMP ('calcola-icon-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $pngs = foreach ($size in $Sizes) {
        $name = if ($size -le 24) { 'calcola-small.svg' } else { 'calcola.svg' }
        , (Render-Svg (Join-Path $Assets $name) $size $work)
    }
}
finally { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }

$stream = [System.IO.MemoryStream]::new()
$writer = [System.IO.BinaryWriter]::new($stream)
$writer.Write([uint16]0)                    # reserved
$writer.Write([uint16]1)                    # 1 = icon
$writer.Write([uint16]$Sizes.Count)
$offset = 6 + 16 * $Sizes.Count
for ($i = 0; $i -lt $Sizes.Count; $i++) {
    $side = [byte]($Sizes[$i] % 256)        # 0 means 256
    $writer.Write($side)
    $writer.Write($side)
    $writer.Write([uint16]0)                # palette colours, reserved
    $writer.Write([uint16]1)                # planes
    $writer.Write([uint16]32)               # bits per pixel
    $writer.Write([uint32]$pngs[$i].Length)
    $writer.Write([uint32]$offset)
    $offset += $pngs[$i].Length
}
foreach ($png in $pngs) { $writer.Write([byte[]]$png) }
$writer.Flush()
[System.IO.File]::WriteAllBytes((Join-Path $Assets 'calcola.ico'), $stream.ToArray())
"assets/calcola.ico: $($stream.Length) bytes, sizes $($Sizes -join ', ')"
