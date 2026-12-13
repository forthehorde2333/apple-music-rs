# 首次启动：Windows SmartScreen 提示的处理

## 你会看到什么

双击exe 后，Windows 可能弹出蓝色窗口：

> **Windows 已保护你的电脑**
> Microsoft Defender SmartScreen 阻止了无法识别的应用启动。
> 应用：apple-music-rs.exe
> 发行者：发布者未知

底部有两个按钮：**仍要运行** / **不运行**。

## 为什么会出现

这个程序没有购买代码签名证书（个人项目很常见）。SmartScreen 对没有签名、没有信誉记录的新 exe 会默认拦截 —— 这不代表程序有病毒。

## 怎么做（点一次，以后不再提示）

1. 确认你打开的 exe 来自这个项目目录：`D:\Atlas\dsh\apple-music-rs\dist\apple-music-rs.exe`
2. 在蓝色窗口里点 **仍要运行**
3. 程序正常启动后，Windows 会记住这个文件的决定，以后双击不会再提示

**注意**：如果你重新构建 exe（跑 `build.ps1`），文件哈希会变，SmartScreen 可能再次提示，再点一次「仍要运行」即可。

## 点「仍要运行」后仍然被拦截怎么办

极少数情况下点完没反应，可以手动解除本机阻断：

```powershell
Unblock-File "D:\Atlas\dsh\apple-music-rs\dist\apple-music-rs.exe"
```

然后重新双击。

## 想彻底不看到这个提示

唯一的根治办法是给 exe 签一个代码签名证书（OV 或 EV 证书，几百到几千元/年）。个人项目通常不值得。

---

一句话：**点「仍要运行」是安全的，程序没有签名所以第一次会被拦，之后就记住了。**