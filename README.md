<p align="center"><strong>English</strong> &nbsp; · &nbsp; <a href="README.zh-CN.md"><strong>简体中文</strong></a> &nbsp; · &nbsp; <a href="README.zh-CN.md#首次打开">中文安装与签名说明</a></p>

<p align="center"><img src="Icon/Glint.iconset/icon_128x128@2x.png" width="108" alt="Glint"></p>

<h1 align="center">Glint · 灵犀</h1>

<p align="center">A floating system monitor for macOS, built with Rust and Rune.</p>

<p align="center"><a href="https://github.com/SivanCola/Glint/releases/download/v0.1.0-m3.6/Glint-M3-arm64.zip"><strong>Download for Apple silicon</strong></a> &nbsp; · &nbsp; <a href="#first-launch">First launch</a> &nbsp; · &nbsp; <a href="https://github.com/SivanCola/Glint/releases/tag/v0.1.0-m3.6">Release notes</a></p>

See CPU load, memory use and network traffic in a corner of your desktop. Click a reading to see the last 60 seconds. Drag the window out of the way or let clicks pass through it.

| Two rows | Horizontal | Vertical Mini |
| :---: | :---: | :---: |
| <img src="docs/m3/hud.png" width="230" alt="Dark two-row layout"> | <img src="docs/m3/line.png" width="370" alt="Light horizontal layout"> | <img src="docs/m3/compact.png" width="128" alt="Vertical Mini with GPU usage"> |

**M3 preview, build 6** · Apple silicon (arm64) · macOS 14 or later, tested on an M4 Max with macOS 27.2.1. The app interface is currently in Simplified Chinese. The language links switch the documentation.

## Install

> [!IMPORTANT]
> This preview has an **ad-hoc signature**. It has no Developer ID signature or Apple notarization. macOS may block the first launch because it cannot verify the developer or check this build for malware. Read [First launch](#first-launch) before opening it.

1. Download the [Glint ZIP](https://github.com/SivanCola/Glint/releases/download/v0.1.0-m3.6/Glint-M3-arm64.zip) and the matching [SHA-256 file](https://github.com/SivanCola/Glint/releases/download/v0.1.0-m3.6/Glint-M3-arm64.zip.sha256) from the [same release](https://github.com/SivanCola/Glint/releases/tag/v0.1.0-m3.6). Keep both in Downloads with their original names. GitHub’s **Source code** archives contain the project files only.
2. In Terminal, check the ZIP before extracting it.

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Glint-M3-arm64.zip.sha256
   ```

   Expect `Glint-M3-arm64.zip: OK`. If the check fails, stop and download both files again. A matching checksum confirms that the ZIP matches the published file. It cannot establish who signed it or guarantee its safety.
3. Quit any older copy of Glint. Double-click the ZIP in Finder, move `Glint.app` to **Applications**, then double-click it there.

## First launch

If Glint opens, look in the **upper-right corner** of the main display. The first-run hint lasts about five seconds. Glint has no permanent Dock or menu bar icon.

**If macOS cannot verify the developer or check the app for malware**, proceed only if you trust this release and the checksum matches.

1. Dismiss the alert with **Done** or **Cancel**.
2. Open **System Settings → Privacy & Security**. Scroll to **Security** and find the message for **Glint**.
3. Click **Open Anyway**, authenticate if prompted, then confirm **Open**. This creates an exception for this app. Leave Gatekeeper enabled.

The button is normally available for [about an hour after an attempted launch](https://support.apple.com/guide/mac-help/mh40616/mac). If it is missing, try opening Glint from Applications once more and check again. A managed Mac may require administrator approval.

**If macOS says the app is damaged, will harm your computer, or contains malware**, stop. Do not override that alert. Discard the copy. For a damaged download, get a fresh copy from the release page and verify it again. If the warning persists, [report it](https://github.com/SivanCola/Glint/issues) with the exact message and your macOS version. See [Apple’s guide to opening apps safely](https://support.apple.com/en-us/102445).

## Use Glint

- **Choose readings.** Right-click to switch to Mini, or choose **悬浮窗设置** (Settings) → **常驻指标** (Visible metrics). Pick one to four and use the arrows to reorder them. Click **完成** to save or **取消** to discard the preview.
- **Explore trends.** Click a reading for CPU, memory, GPU or network history. The lower rows open memory pressure, CPU temperature, fan speed and disk usage. CPU temperature support is currently limited to the M4 Max.
- **Keep working.** **固定位置** locks the position while keeping clicks active. **鼠标穿透** passes clicks to the window underneath. **隐藏悬浮窗** hides the panel and pauses sampling.
- **Find it again.** Reopen `Glint.app` in Applications to restore the panel, turn off click-through and open Settings. Choose **退出灵犀 · Glint** from the right-click menu to quit.

<p align="center"><img src="docs/m3/detail.png" width="330" alt="GPU history, memory pressure, CPU temperature, fan speed and disk usage"></p>

Glint keeps the last minute of readings in memory. By default, it writes no metrics log and uploads no telemetry. Normal monitoring requires no administrator, Accessibility or Screen Recording privileges. Launch at login and global shortcuts are opt-in.

## Build from source

Install Apple’s Command Line Tools and [Rust via rustup](https://rustup.rs/). The project pins Rust 1.99.1 and the Rune revision. The first build downloads dependencies.

```sh
git clone https://github.com/SivanCola/Glint.git
cd Glint
./tools/build-local
open dist/Glint.app
```

The local build uses the same ad-hoc signing method. Use `./tools/build-local --zip` to create a ZIP and its own checksum. The published checksum applies only to the downloadable preview.

<details>
<summary>Development and tests</summary>

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

[Application](apps/glint/) · [Native adapters](crates/macos/) · [Metrics](crates/metrics/) · [Rune UI](crates/ui/) · [Icon assets](Icon/README.md)

Chinese documentation includes the [user guide](docs/quickstart.md), [metric definitions](docs/m2/METRICS.md), [test report](docs/m3/REPORT.md), [roadmap](docs/IMPLEMENTATION_PLAN.md) and [developer notes](docs/development.zh-CN.md).

</details>

[简体中文](README.zh-CN.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)
