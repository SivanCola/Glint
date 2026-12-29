<p align="center"><strong>English</strong> &nbsp; · &nbsp; <a href="README.zh-CN.md"><strong>简体中文</strong></a> &nbsp; · &nbsp; <a href="README.zh-CN.md#首次打开">中文安装与签名说明</a></p>

<p align="center"><img src="Icon/Glint.iconset/icon_128x128@2x.png" width="108" alt="Glint"></p>

<h1 align="center">Glint · 灵犀</h1>

<p align="center">See CPU load, memory usage and network speeds in a floating window on your Mac.</p>

<p align="center"><a href="https://github.com/SivanCola/Glint/releases/download/v0.1.0-m4c.9/Glint-M4C-arm64.zip"><strong>Download for Apple silicon</strong></a> &nbsp; · &nbsp; <a href="#glint-in-action">Watch the demo</a> &nbsp; · &nbsp; <a href="#first-launch">First launch</a> &nbsp; · &nbsp; <a href="https://github.com/SivanCola/Glint/releases/tag/v0.1.0-m4c.9">Release notes</a></p>

<p align="center"><img src="docs/media/desktop.jpg" width="100%" alt="Glint on the macOS desktop with four live readings and the 60-second chart open"></p>

**M4C preview, build 9** · Apple silicon (arm64) · macOS 14 or later, tested on an M4 Max with macOS 27.3.1. The app interface is currently in Simplified Chinese. The language links switch the documentation. This pre-release includes the new palettes, classic and glass materials, and validation tools. Automated local checks and accuracy comparisons pass. Full display-awake performance and 24-hour soak acceptance remain in progress, so this build is not a final release.

## Install

> [!IMPORTANT]
> This preview has an **ad-hoc signature**. It has no Developer ID signature or Apple notarization. macOS may block the first launch because it cannot verify the developer or check this build for malware. Read [First launch](#first-launch) before opening it.

1. Download the [Glint ZIP](https://github.com/SivanCola/Glint/releases/download/v0.1.0-m4c.9/Glint-M4C-arm64.zip) and the matching [SHA-256 file](https://github.com/SivanCola/Glint/releases/download/v0.1.0-m4c.9/Glint-M4C-arm64.zip.sha256) from the [same release](https://github.com/SivanCola/Glint/releases/tag/v0.1.0-m4c.9). Keep both in Downloads with their original names. GitHub’s **Source code** archives contain the project files only.
2. In Terminal, check the ZIP before extracting it.

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Glint-M4C-arm64.zip.sha256
   ```

   Expect `Glint-M4C-arm64.zip: OK`. If the check fails, stop and download both files again. A matching checksum confirms that the ZIP matches the published file. It cannot establish who signed it or guarantee its safety.
3. Quit any older copy of Glint. Double-click the ZIP in Finder, move `Glint.app` to **Applications**, then double-click it there.

## First launch

If Glint opens, look in the **upper-right corner** of the main display. The first-run hint lasts about five seconds. Glint has no permanent Dock or menu bar icon.

**If macOS cannot verify the developer or check the app for malware**, proceed only if you trust this release and the checksum matches.

1. Dismiss the alert with **Done** or **Cancel**.
2. Open **System Settings → Privacy & Security**. Scroll to **Security** and find the message for **Glint**.
3. Click **Open Anyway**, authenticate if prompted, then confirm **Open**. This creates an exception for this app. Leave Gatekeeper enabled.

The button is normally available for [about an hour after an attempted launch](https://support.apple.com/guide/mac-help/mh40616/mac). If it is missing, try opening Glint from Applications once more and check again. A managed Mac may require administrator approval.

**If macOS says the app is damaged, will harm your computer, or contains malware**, stop. Do not override that alert. Discard the copy. For a damaged download, get a fresh copy from the release page and verify it again. If the warning persists, [report it](https://github.com/SivanCola/Glint/issues) with the exact message and your macOS version. See [Apple’s guide to opening apps safely](https://support.apple.com/en-us/102445).

## Glint in action

Drag the window into place and right-click to switch to Mini. Click CPU to see the last minute of activity. Turn on click-through to work in the window underneath.

<p align="center"><img src="docs/media/demo.gif" width="640" alt="Glint moves across the desktop, shrinks to Mini, opens CPU history and enables click-through"></p>

<p align="center"><sub>Recorded on macOS with live readings and scripted input.</sub></p>

### Window layouts

With the default three readings, Mini reduces the two-row window from 260 × 58 to 190 × 40 points. Use a single row along the top of your screen or stack readings beside another window.

| Standard | Mini |
| :---: | :---: |
| <img src="docs/media/standard.png" width="260" alt="Standard layout with CPU, memory and network speeds"> | <img src="docs/media/mini.png" width="190" alt="The same readings in Mini"> |
| **Horizontal** | **Vertical** |
| <img src="docs/media/horizontal.png" width="371" alt="A single row in light mode"> | <img src="docs/media/vertical.png" width="142" alt="Vertical Mini with GPU usage"> |

## Use Glint

- **Choose readings.** Right-click to switch to Mini, or choose **悬浮窗设置** (Settings) → **常驻指标** (Visible metrics). Pick one to four readings. Drag a visible reading or focus it and press the up or down arrow key to reorder it. Hidden readings stay below in a fixed order. Click **完成** to save or **取消** to discard the preview.
- **Explore trends.** Click a reading for CPU, memory, GPU or network history. The lower rows open memory pressure, CPU temperature, fan speed and disk usage. CPU temperature support is currently limited to the M4 Max.
- **Keep working.** **固定位置** locks the position while keeping clicks active. **鼠标穿透** passes clicks to the window underneath. **隐藏悬浮窗** hides the panel and pauses sampling.
- **Find it again.** Reopen `Glint.app` in Applications to restore the panel, turn off click-through and open Settings. Choose **退出灵犀 · Glint** from the right-click menu to quit.

### Live charts

| CPU | Network |
| :---: | :---: |
| <img src="docs/media/cpu.png" width="345" alt="CPU load over the last minute"> | <img src="docs/media/network.png" width="345" alt="Download and upload rates over the last minute"> |

<details>
<summary>View memory and GPU charts</summary>

| Memory | GPU |
| :---: | :---: |
| <img src="docs/media/memory.png" width="345" alt="Memory usage and pressure"> | <img src="docs/media/gpu.png" width="345" alt="GPU utilization over the last minute"> |

</details>

### Appearance and visible metrics

Preview changes on the desktop as you adjust the theme, text size and opacity. Pick up to four readings and arrange them in the order you prefer.

| Appearance · Dark | Visible metrics · Light |
| :---: | :---: |
| <img src="docs/media/appearance.png" width="385" alt="Dark appearance settings"> | <img src="docs/media/metrics.png" width="385" alt="Light settings for choosing and ordering metrics"> |

Glint keeps the last minute of readings in memory. By default, it writes no metrics log and uploads no telemetry. Normal monitoring requires no administrator, Accessibility or Screen Recording privileges. Launch at login and global shortcuts are opt-in.

## Build from source

Glint is built with Rust and Rune. Install Apple’s Command Line Tools and [Rust via rustup](https://rustup.rs/). The project pins Rust 1.99.1 and the Rune revision. The first build downloads dependencies.

```sh
git clone https://github.com/SivanCola/Glint.git
cd Glint
./tools/build-local
open dist/Glint.app
```

The local build uses the same ad-hoc signing method. Use `./tools/build-local --zip` to create a ZIP and its own checksum. The published checksum applies only to the downloadable preview.

<details>
<summary>Development and tests</summary>

[Glint CI](https://github.com/SivanCola/Glint/actions/workflows/ci.yml) checks formatting, runs Clippy and tests, and builds the workspace on Apple silicon for every pull request and push to `main`. Published releases and manual runs also produce a verified app ZIP and SHA-256 checksum. Download the `Glint-macOS-arm64` artifact from the run within 14 days.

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
