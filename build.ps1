$ErrorActionPreference = 'Stop'

Write-Host '构建 release...'
cargo build --release

if ($LASTEXITCODE -ne 0) {
    Write-Error '构建失败'
    exit 1
}

New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item target/release/apple-music-rs.exe dist/ -Force

$size = (Get-Item dist/apple-music-rs.exe).Length / 1MB
Write-Host ('完成: dist\apple-music-rs.exe ({0:N2} MB)' -f $size)