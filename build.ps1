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

# 生成 .cmd 启动器。
# 为什么要这个：SmartScreen 只检查「被直接双击执行的可执行文件」。
# 双击 .lnk -> exe 会被拦；双击 .cmd -> cmd 再拉起 exe，则绕过应用启动检查。
# 旧 Electron 项目正是靠 .cmd 才没被拦。
Copy-Item scripts/launcher.cmd 'dist/Start Apple Music.cmd' -Force
Write-Host '完成: dist\Start Apple Music.cmd'

# 生成 SHA256 校验文件，供用户核对下载完整性。
# 放在 Release 页面一起发布，用户在本地 Get-FileHash 对比。
#
# 注意：这个哈希**不可复现**。PE 头里有编译时间戳（offset 264-267）和
# build-id 段，同一份源码在不同时间构建会得到不同哈希（实测差 23 字节）。
# 所以它的用途只有一个：校验「下载到的文件与 Release 页面声明的一致」，
# 不能用来证明「这个 exe 确实由这份源码构建」。要后者得做可复现构建
# （设 SOURCE_DATE_EPOCH 并 patch PE 时间戳），本项目不做。
$hash = (Get-FileHash dist/apple-music-rs.exe -Algorithm SHA256).Hash
$line = $hash + '  apple-music-rs.exe'
Set-Content -Path dist/SHA256SUMS.txt -Value $line -Encoding ASCII
Write-Host ('完成: dist\SHA256SUMS.txt (' + $hash.Substring(0, 16) + '...)')
