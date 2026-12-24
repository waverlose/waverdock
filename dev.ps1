param([switch]$Watch,[switch]$Reuse)
$ErrorActionPreference = 'Stop'
if ($Watch -and $Reuse) { throw 'Use -Watch or -Reuse, not both.' }
Push-Location $PSScriptRoot
try {
    $preview = Join-Path $PSScriptRoot 'dev-preview'
    [void][IO.Directory]::CreateDirectory($preview)
    $target = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $PSScriptRoot 'target' }
    $fast = Join-Path $target 'fast\WaverDock.exe'
    $config = Join-Path $preview 'settings.json'
    $pins = Join-Path $preview 'pins.json'
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    if (!(Test-Path -LiteralPath $config)) {
        [IO.File]::WriteAllText($config, (@{style=@{theme='Black'};running=@{enabled=$true;limit=3}} | ConvertTo-Json -Depth 5),$utf8)
    }
    if (!(Test-Path -LiteralPath $pins)) {
        $sample = @("$env:windir\explorer.exe","$env:windir\System32\notepad.exe","$env:windir\System32\calc.exe","$env:windir\System32\mspaint.exe","$env:windir\System32\control.exe")
        [IO.File]::WriteAllText($pins,($sample | ConvertTo-Json),$utf8)
    }
    function Stamp($items) {
        ($items | ForEach-Object { "$($_.Name):$($_.Length):$($_.LastWriteTimeUtc.Ticks)" }) -join '|'
    }
    $lastCode = ''
    $lastConfig = ''
    $exe = $null
    do {
        $sources = @(Get-ChildItem src -Recurse -File -Filter *.rs) + @(Get-Item Cargo.toml,Cargo.lock,build.rs,app.manifest) + @(Get-ChildItem -File -Filter *.png -Path (Join-Path $PSScriptRoot '素材'))
        $code = Stamp $sources
        $data = Stamp (Get-Item -LiteralPath $config,$pins)
        $compile = !$Reuse -and $code -ne $lastCode
        if ($compile -or $lastConfig -ne $data) {
            $lastCode = $code
            $lastConfig = $data
            $timer = [Diagnostics.Stopwatch]::StartNew()
            try {
                if ($compile) {
                    $exe = $null
                    & cargo build --profile fast --locked
                    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
                    $exe = $fast
                } elseif ($Reuse) {
                    $exe = if (Test-Path $fast) { $fast } else { Join-Path $PSScriptRoot 'WaverDock.exe' }
                }
                if (!$exe -or !(Test-Path $exe)) { throw 'Build once without -Reuse first.' }
                $settings = [IO.File]::ReadAllText($config) | ConvertFrom-Json
                $null = [IO.File]::ReadAllText($pins) | ConvertFrom-Json
                $file = switch ($settings.style.theme) { 'Black' {'black.png'} 'Purple' {'purple.png'} default {'settings.png'} }
                $start = [DateTime]::UtcNow
                $p = Start-Process -FilePath $exe -WorkingDirectory $preview -ArgumentList '--ui-preview' -WindowStyle Hidden -PassThru
                if (!$p.WaitForExit(15000) -or $p.ExitCode -ne 0) { throw 'Preview failed.' }
                foreach ($name in 'apps.png',$file) {
                    if ((Get-Item -LiteralPath (Join-Path $preview $name)).LastWriteTimeUtc -lt $start) { throw 'Preview was not updated.' }
                }
                if ($file -ne 'settings.png') { Copy-Item -LiteralPath (Join-Path $preview $file) -Destination (Join-Path $preview 'settings.png') -Force }
                $mode = if ($compile) {'incremental'} else {'no build'}
                Write-Host "$mode | $($timer.ElapsedMilliseconds) ms | $preview\apps.png, settings.png"
            } catch {
                if (!$Watch) { throw }
                Write-Warning $_
            }
        }
        if ($Watch) { Start-Sleep -Milliseconds 500 }
    } while ($Watch)
} finally { Pop-Location }

