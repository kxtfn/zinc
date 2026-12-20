param([switch]$SmokeTest)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    cargo build --locked --release
    if ($LASTEXITCODE) {throw 'Build failed'}
    $target = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    $version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
    $exe = Join-Path $target 'release\zinc.exe'
    $ico = Get-ChildItem (Join-Path $target 'release\build') -Recurse -Filter zinc.ico | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $compiler = @(
        (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        ([Environment]::GetFolderPath('ProgramFilesX86') + '\Inno Setup 6\ISCC.exe'),
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    if (!$compiler -or !$ico) {throw 'Inno Setup 6 and the generated Zinc icon are required'}
    $defs = @('/Q',"/DAppVersion=$version","/DExeFile=$exe","/DIconFile=$($ico.FullName)")
    if ($SmokeTest) {
        $test = Join-Path $target 'setup-test'
        $defs += @('/DSmokeTest',"/O$test")
    }
    if (!$SmokeTest) {
        $stage = Join-Path $target ('setup-' + [guid]::NewGuid().ToString())
        $defs += "/O$stage"
    }
    & $compiler @defs (Join-Path $PSScriptRoot 'zinc.iss')
    if ($LASTEXITCODE) {throw 'ISCC failed'}
    if ($SmokeTest) {
        $dest = Join-Path $test ([guid]::NewGuid().ToString())
        $argsList = @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-',"/DIR=""$dest""","/LOG=""$dest.log""")
        $p = Start-Process -FilePath "$test\Zinc-Setup-$version-x64.exe" -WindowStyle Hidden -ArgumentList $argsList -Wait -PassThru
        if ($p.ExitCode -or (Get-FileHash "$dest\Zinc.exe").Hash -ne (Get-FileHash $exe).Hash) {throw 'Setup smoke test failed'}
        if (Test-Path -LiteralPath "$dest\apo-selected.txt") {throw 'APO must be opt-in'}
        $p = Start-Process -FilePath "$test\Zinc-Setup-$version-x64.exe" -WindowStyle Hidden -ArgumentList ($argsList + '/TASKS=equalizerapo') -Wait -PassThru
        if ($p.ExitCode -or !(Test-Path -LiteralPath "$dest\apo-selected.txt")) {throw 'APO task selection failed'}
        # Run the real linking commands against an isolated mock APO folder and portable settings.
        New-Item -ItemType File -Path "$dest\Zinc.portable" | Out-Null
        $mock = New-Item -ItemType Directory -Path "$dest\Mock APO"
        Set-Content "$mock\config.txt" 'Preamp: -1 dB' -Encoding ascii
        $before = (Get-FileHash "$mock\config.txt").Hash
        foreach ($mode in @('--link-apo','--link-apo','--unlink-apo')) {
            $p = Start-Process -FilePath "$dest\Zinc.exe" -WindowStyle Hidden -ArgumentList @($mode,('"' + $mock.FullName + '"')) -Wait -PassThru
            if ($p.ExitCode) {throw "EQ test failed $mode"}
            if ($mode -eq '--link-apo') {
                $includes = @(Select-String -Path "$mock\config.txt" -SimpleMatch 'Include: Zinc-EQ.txt')
                $settings = Get-Content "$dest\ZincData\settings.json" -Raw | ConvertFrom-Json
                if (!$settings.auto_eq -or $includes.Count -ne 1 -or !(Test-Path "$mock\Zinc-EQ.txt")) {throw 'Profile link failed'}
            }
        }
        if ((Get-FileHash "$mock\config.txt").Hash -ne $before) {throw 'Unlink modified unrelated APO settings'}
        Write-Output 'Verified installer, opt-in APO task, profile linking, repeated setup and unlink.'
    } else {
        New-Item -ItemType Directory -Force dist | Out-Null
        Copy-Item -LiteralPath "$stage\Zinc-Setup-$version-x64.exe" -Destination dist -Force
        $portable = Join-Path $target 'portable'
        New-Item -ItemType Directory -Force $portable | Out-Null
        Copy-Item $exe "$portable\Zinc.exe" -Force
        New-Item -ItemType File -Force "$portable\Zinc.portable" | Out-Null
        Compress-Archive -Path "$portable\Zinc.exe","$portable\Zinc.portable","docs\guide.ru.md" -DestinationPath "dist\Zinc-$version-x64.zip" -Force
        Get-FileHash "dist\Zinc-Setup-$version-x64.exe","dist\Zinc-$version-x64.zip" | ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" } | Set-Content dist\SHA256SUMS.txt -Encoding ascii
    }
} finally {Pop-Location}
