# apple-music-rs

[![CI](https://github.com/forthehorde2333/apple-music-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/forthehorde2333/apple-music-rs/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/forthehorde2333/apple-music-rs)](https://github.com/forthehorde2333/apple-music-rs/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**English** | [简体中文](README.zh-CN.md)

An Apple Music desktop shell for Windows, built with Rust + [wry](https://github.com/tauri-apps/wry) + WebView2.

The UI is 100% the `music.apple.com` web player. Rust only handles the window, the tray icon, and system integration.

> A 0.75 MB exe. Frameless window, lives in the tray, keeps playing when you close it.

> [!WARNING]
> **Windows will show a SmartScreen prompt on first run**
>
> Double-clicking the exe may show "Windows protected your PC / Unknown publisher". This is not malware — the project simply has no code signing certificate.
>
> **Click "More info" → "Run anyway"** and it will not prompt again for that build.
>
> Two safer alternatives:
> - **Build from source** (see [Building](#building)) — a locally compiled exe carries no Mark-of-the-Web and will not trigger the prompt
> - **Verify the SHA256** (every release ships a checksum)
>
> Why no signature: see [first-run notes](docs/首次启动-SmartScreen说明.md). In short, signing only turns "Unknown publisher" into "Some Company" — the blue box still appears until enough users have run it.

## Why this exists

Apple ships a native Apple Music app for macOS only. On Windows the usual approach is wrapping the web player in Electron, which costs a 367 MB runtime (and still requires dealing with Widevine DRM and VMP signing).

WebView2 ships a Microsoft-signed Widevine CDM, so this route eliminates the runtime entirely — disk usage goes from 367 MB to 0, and the exe itself is 0.75 MB.

Measured on the same page (`music.apple.com/cn/new`):

| Metric | Electron (castLabs 44) | This project (WebView2) |
|---|---|---|
| Runtime on disk | 367 MB | **0** (ships with Windows) |
| exe size | — | **0.75 MB** |
| Private memory | 591 MB | 591 MB |

**Memory is not the selling point here.** Breakdown: 444 MB is the Apple Music page itself, 147 MB is fixed Chromium overhead, and the shell accounts for only 37 MB. There is nothing to squeeze. Any Chromium-based runtime pays the first two.

## Features

- **Frameless window** with three Windows 11-style buttons in the top-right (minimize / maximize / close, 46×32px). The top 32px is both title bar and drag region. All four edges resize.
- **Tray resident.** Closing the window hides it to the tray and playback continues. Tray menu: Show window / Hide to tray / Reload page / Quit.
- **Maximize icon sync** (□ ↔ ❐) across double-click, Win+↑, and the button itself.
- **Widevine DRM works** — full tracks play (depends on the system WebView2 runtime).
- **Portable.** Login state lives in a `data\` folder next to the exe.
- **Single instance**, enforced with a named mutex.

**What this project does not do**: it does not redraw Apple's UI, does not drive Apple's DOM, and does not implement player features. Whatever the Apple Music web player has is what you get.

## Download and verify

Two options:

| Option | Best for | SmartScreen |
|---|---|---|
| Download the exe from Releases | Just want to use it | Prompts once — click "More info" → "Run anyway" |
| Build from source | Care about safety, have Rust installed | **No prompt** (no Mark-of-the-Web) |

### Verify SHA256

Every release includes `SHA256SUMS.txt`. After downloading:

```powershell
Get-FileHash .\apple-music-rs.exe -Algorithm SHA256
# compare against the value on the release page
```

Or with certutil:

```cmd
certutil -hashfile apple-music-rs.exe SHA256
```

### Clear the block on a single file

If you would rather not click "Run anyway" every time, remove the Mark-of-the-Web from the file:

```powershell
Unblock-File .\apple-music-rs.exe
```

Or: right-click the file → Properties → check "Unblock" at the bottom → OK.

## Building

**Building from source is recommended.** The output is generated on your machine, carries no Mark-of-the-Web, and is least likely to be blocked by SmartScreen.

Prerequisites:

- Rust 1.85+ (`x86_64-pc-windows-msvc` toolchain)
- Visual Studio Build Tools 2022 with the "Desktop development with C++" workload
- Windows SDK 10.0.26100 or newer

```powershell
git clone https://github.com/forthehorde2333/apple-music-rs.git
cd apple-music-rs
.\build.ps1
```

Output:

```
dist\
  apple-music-rs.exe        <- main executable
  Start Apple Music.cmd     <- launcher (see "Why a .cmd launcher" below)
  data\                     <- created on first run, holds login state
```

For development, just run `cargo run`.

> `cargo build --release` only updates `target\release`, not `dist`. To refresh `dist`, run `build.ps1`.

### Why a .cmd launcher

Windows SmartScreen only inspects the **executable you double-click directly**:

- Double-click `apple-music-rs.exe` → SmartScreen intercepts it
- Double-click `Start Apple Music.cmd` → the script is checked instead (not subject to this restriction), and it launches the exe — **no interception**

So starting via `Start Apple Music.cmd` is the least friction. Launching the exe directly also works; see the next section.

## Data directory

Login state and cache live in `data\` next to the exe:

```
apple-music-rs.exe
data\          <- WebView2 user data (cookies, cache, Local Storage)
```

**Limitation**: this directory **cannot be moved across machines**. WebView2 encrypts cookies with a Windows DPAPI key scoped to the user account, so a different machine or Windows user cannot decrypt it and you will have to sign in again. Moving it to another folder on the same machine is fine.

## Known limitations

1. **Single instance**: a second launch exits silently instead of focusing the existing window.
2. **The taskbar media flyout shows "Microsoft Edge WebView2"** instead of "Apple Music". This is fixed WebView2 behavior and cannot be changed.
3. **Widevine depends on the system WebView2 runtime.** Runtime updates can affect DRM; if something breaks, work through the checklist below.
4. **Navigation allowlist**: only Apple domains are permitted (`music.apple.com` / `idmsa.apple.com` / `authorize.music.apple.com` / `account.apple.com` / `appleid.apple.com`), matched exactly against the parsed host. External links are blocked and do not open a browser.
5. **Right-clicking the title bar opens the Windows system menu.** Fixed `app-region` behavior in WebView2; Microsoft still provides no way to disable it ([WebView2Feedback#3565](https://github.com/MicrosoftEdge/WebView2Feedback/issues/3565)).
6. **Aero Snap is unverified.** Whether dragging to the top edge maximizes the window has not been tested.

## Widevine troubleshooting

If playback is silent or reports a DRM error, check these in order:

1. **WebView2 runtime version** (needs 123+)
   ```powershell
   (Get-Item "C:\Program Files (x86)\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe").VersionInfo.FileVersion
   ```
2. **Whether the Widevine CDM exists**
   ```powershell
   Test-Path "C:\Program Files (x86)\Microsoft\EdgeWebView\Application\<version>\WidevineCdm\_platform_specific\win_x64\widevinecdm.dll"
   ```
3. **Only `SW_SECURE_CRYPTO` is available**; `HW_SECURE_CRYPTO` is not supported (measured on this machine).
4. **Account region.** A China IP gets redirected to `/cn`, where a US subscription only allows 30-second previews — that is a region problem, not a DRM problem.

## Architecture

```
src/
  main.rs      entry point, event loop, single-instance lock, injection scheduling, maximize icon sync
  app.rs       UserEvent / WindowCmd / TrayCmd / HideMode / hide / show
  window.rs    frameless window creation, resize edge hit-testing (parent window subclass), icons
  webview.rs   WebView2 creation, IPC registration, navigation allowlist, toast, maximize state injection
  inject.rs    builds the injected script (reads shell.js / shell.css, substitutes placeholders)
  shell.js     injected JS (title bar, SVG buttons, toast, maximize icon hook)
  shell.css    injected CSS (overlay title bar, button styling)
  ipc.rs       IPC message parsing (JSON -> IpcCommand)
  tray.rs      tray icon and menu
  paths.rs     exe directory, data directory, writability checks
  error.rs     AppError and its messages
```

Roughly 1150 lines including the injected JS/CSS.

### Pitfalls worth reading before changing code

**The injected script must wait for the DOM.** `AddScriptToExecuteOnDocumentCreated` runs the instant the document is created, when `document.documentElement` is still `null`. Calling `appendChild` then throws, and the whole script fails silently. That is why every DOM operation in `shell.js` is wrapped in `DOMContentLoaded`.

**The CSS must be wrapped in a backtick template literal.** `shell.js` uses `` style.textContent = `__CSS__` ``, not single quotes. With single quotes, a multi-line comment inside the CSS introduces a raw newline into the string literal — a JS syntax error, a silently failed injection, and no compile-time warning whatsoever.

**The title bar is an overlay and takes no layout space.** Apple's `.scrollable-page` computes its height from `100vh`, and `vh` always equals the full viewport regardless of any parent's padding, border, or absolute positioning. Any approach that makes the title bar "reserve space" pushes the bottom of the content 32px out of view. The correct approach is to let the Apple page fill the viewport and float the title bar with `position:fixed`.

**Dragging relies on `app-region: drag`.** wry enables `IsNonClientRegionSupportEnabled` by default, so CSS alone is enough — no Rust code. Note that WebView2 152+ inherits the property into child elements, so every child of the title bar needs an explicit `app-region: no-drag`.

**Resizing relies on subclassing the parent window.** tao's `WM_NCHITTEST` is swallowed by the WebView2 child window, so a `SetWindowSubclass` layer on the parent window supplies the missing handling and returns `HTLEFT` and friends when the cursor is over an edge.

**The taskbar icon needs to be set separately.** tao's `with_window_icon` only sets `ICON_SMALL`, while the taskbar reads `ICON_BIG`, so `WindowExtWindows::set_taskbar_icon` has to be called as well.

**Injection must be limited to the main frame.** On Windows, wry injects scripts into every subframe, so `shell.js` starts with `if (window.top !== window.self) return;` — otherwise every iframe draws a duplicate set of buttons.

**The squashing rules only apply to the main site.** The login page (`idmsa.apple.com`) is a conventional scrolling page, and a global `overflow:hidden` would make the sign-in form unscrollable. The rules are therefore gated on `location.host === 'music.apple.com'`.

## Contributing

Issues and pull requests are welcome. Reading the pitfalls above before changing code will save you time.

Before submitting, run:

```powershell
cargo test
cargo build --release
```

## Documentation

- [Design document](docs/superpowers/specs/2026-12-11-apple-music-rs-design.md) (Chinese): why a shell, why WebView2, Widevine research
- [Title bar redesign](docs/superpowers/specs/2026-12-13-titlebar-windows-style-design.md) (Chinese): Windows-style buttons and the bottom clipping bug
- [Resource usage measurements](docs/reports/20261211-资源占用实测.md) (Chinese): full Electron vs WebView2 data
- [First-run notes](docs/首次启动-SmartScreen说明.md) (Chinese): handling the SmartScreen prompt

## License

[MIT](LICENSE)

Apple, Apple Music, and related trademarks are property of Apple Inc. This project is not affiliated with, authorized, or endorsed by Apple Inc.
