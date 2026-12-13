# 首次启动：Windows SmartScreen 提示的处理

## 你会看到什么

双击 `apple-music-rs.exe` 后，Windows 可能弹出蓝色窗口：

> **Windows 已保护你的电脑**
> Microsoft Defender SmartScreen 阻止了无法识别的应用启动。
> 应用：apple-music-rs.exe
> 发行者：发布者未知

底部有两个按钮：**仍要运行** / **不运行**。

## 为什么会出现

这个程序**没有购买代码签名证书**，没有数字签名。Windows 无法验证「发布者」，而 SmartScreen 对「无签名 + 无信誉记录」的新 exe 默认拦截。

**这不代表程序有病毒。** 项目全部源代码公开，审计成本很低。

## 三种处理方式

### 方式一：用 `Start Apple Music.cmd` 启动（推荐）

直接双击 `dist\Start Apple Music.cmd`，**完全不触发拦截**。

原理：SmartScreen 只检查**被直接双击执行的可执行文件**。双击 `.cmd` 时，Windows 检查的是脚本本身（脚本不受此限制），然后由脚本去拉起 exe。

### 方式二：点「仍要运行」

在弹窗上点 **仍要运行**（或先点「更多信息」再点「仍要运行」）。Windows 会放行这一次运行。

⚠️ **无签名 exe 的放行决定不会被永久记住**。每次重新下载或重新构建后，文件哈希变了，可能再弹一次。

### 方式三：手动解除本机阻断

```powershell
Unblock-File ".\dist\apple-music-rs.exe"
```

如果 exe 是从浏览器下载的，会带「来自互联网」标记（`Zone.Identifier`），这个命令会清掉它。清掉后再双击通常就不会弹了。

## 想彻底不看到这个提示

唯一的根治办法是给 exe 签一个代码签名证书（OV 或 EV）。

- **OV 证书**：约 ¥1000–3000 / 年
- **EV 证书**：更贵，还要走人工审核

个人项目通常不值得，所以本项目选择公开源码 + 说明拦截原因。

## 给贡献者

如果你**从源码构建**，产物是本机生成的，不带下载标记，通常不会触发拦截。

```powershell
git clone https://github.com/<your-name>/apple-music-rs.git
cd apple-music-rs
.\build.ps1
```

---

一句话：**用 `Start Apple Music.cmd` 启动就没事。**