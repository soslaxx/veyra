# Run from a checkout with the x64 release binaries already built.
$ErrorActionPreference = 'Stop'
Push-Location (Resolve-Path -LiteralPath "$PSScriptRoot\..\..")
try {
    $expected='E5DA8447DC2C320EDC0FC52FA01885C103DE8C118481F683643CACC3220DAFCE'
    if ((Get-FileHash -LiteralPath 'packaging/windows/wintun.dll' -Algorithm SHA256).Hash -ne $expected) {
        throw 'Unexpected Wintun build'
    }
    $folder = 'dist/Veyra'
    $lic = "$folder/licenses"
    New-Item -ItemType Directory -Force -Path $lic | Out-Null
    Copy-Item -LiteralPath 'target/release/veyra.exe','target/release/veyra-helper.exe','target/release/veyra-awg.exe','packaging/windows/wintun.dll','README.md' -Destination $folder
    Copy-Item -LiteralPath 'packaging/windows/wintun-LICENSE.txt','LICENSE','THIRD_PARTY_NOTICES','assets/fonts/onest/OFL.txt' -Destination $lic
    Copy-Item -LiteralPath 'assets/icons/LICENSE' -Destination "$lic/Lucide.txt"
    Copy-Item -LiteralPath 'assets/map/SOURCE.md' -Destination "$lic/NaturalEarth.md"
    Copy-Item -LiteralPath 'vendor/amneziawg-go/LICENSE' -Destination "$lic/AmneziaWG.txt"
    Copy-Item -LiteralPath 'vendor/rynet/LICENSE'  -Destination "$lic/ryNet.txt"
    Copy-Item -LiteralPath 'packaging/windows/wintun.dll','packaging/windows/wintun-LICENSE.txt' -Destination 'target/release'
    Compress-Archive -LiteralPath $folder -DestinationPath 'dist/Veyra-Portable-x64.zip' -Force -CompressionLevel Optimal
    $compiler = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    if (-not (Test-Path -LiteralPath $compiler)) {
       $compiler = (Get-Command ISCC.exe).Source
    }
    & $compiler /Qp 'packaging/windows/Veyra.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
} finally {
    Pop-Location
}
