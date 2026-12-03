param(
    [string[]] $PackageArguments = @(),
    [string] $ConptyPackage
)

$ErrorActionPreference = 'Stop'
$download = $null
if ($ConptyPackage) {
    $ConptyPackage = (Resolve-Path -LiteralPath $ConptyPackage).Path
}
Push-Location (Join-Path $PSScriptRoot '..')
$previousFlags = [Environment]::GetEnvironmentVariable('RUSTFLAGS')
try {
    $version = rustc +stable -vV
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $target = ($version | Select-String '^host: ').Line.Substring(6)

    $metadata = cargo +stable metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $targetDirectory = ($metadata | ConvertFrom-Json).target_directory
    $binDir = Join-Path $targetDirectory "$target/release"

    $pin = Get-Content -LiteralPath 'crates/pty/conpty-package.json' -Raw | ConvertFrom-Json
    if (!$ConptyPackage) {
        $download = New-Item -ItemType Directory -Path (
            Join-Path ([IO.Path]::GetTempPath()) ('kortty-conpty-' + [Guid]::NewGuid().ToString('N'))
        )
        $ConptyPackage = Join-Path $download.FullName 'Microsoft.Windows.Console.ConPTY.nupkg'
        Invoke-WebRequest -UseBasicParsing -Uri $pin.url -OutFile $ConptyPackage
    }
    if ((Get-FileHash -LiteralPath $ConptyPackage).Hash -ne $pin.package_sha256) {
        throw 'The Windows console package does not match the pinned release.'
    }

    $env:RUSTFLAGS = "$previousFlags -C target-feature=+crt-static".Trim()
    cargo +stable build --locked --workspace --release --target $target
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & (Join-Path $binDir 'kortty-package.exe') --target $target --bin-dir $binDir --windows-conpty $ConptyPackage @PackageArguments
    exit $LASTEXITCODE
} finally {
    [Environment]::SetEnvironmentVariable('RUSTFLAGS', $previousFlags)
    if ($download) {
        Remove-Item -LiteralPath $download.FullName -Recurse -Force
    }
    Pop-Location
}
