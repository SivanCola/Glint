<p align="center"><a href="README.md"><strong>English</strong></a> &nbsp; · &nbsp; <strong>简体中文</strong> &nbsp; · &nbsp; <a href="#首次打开">首次打开与签名说明</a></p>

<p align="center"><img src="Icon/Glint.iconset/icon_128x128@2x.png" width="108" alt="灵犀"></p>

<h1 align="center">灵犀 · Glint</h1>

<p align="center">在 macOS 桌面一角，随时查看 CPU 占用、内存用量和实时网速。</p>

<p align="center"><a href="https://github.com/SivanCola/Glint/releases/download/v0.0.1/Glint-0.0.1-universal.zip"><strong>下载 Mac 通用版</strong></a> &nbsp; · &nbsp; <a href="#操作演示">操作演示</a> &nbsp; · &nbsp; <a href="#安装">安装步骤</a> &nbsp; · &nbsp; <a href="https://github.com/SivanCola/Glint/releases/tag/v0.0.1">版本说明</a></p>

<p align="center"><img src="docs/media/desktop.jpg" width="100%" alt="macOS 桌面上的灵犀小窗，同时展示四项实时读数和 60 秒趋势图"></p>

**0.0.1 正式版 · Universal 2** 适用于 Apple 芯片与 Intel Mac（arm64 + x86_64），要求 macOS 14 或更高版本。应用界面目前仅支持简体中文，顶部的语言切换只影响说明文档。正式版使用 Developer ID 签名，已通过 Apple 公证并写入离线票据，包含多套配色、经典与玻璃材质、60 秒趋势和 M4C 验证工具。Intel 切片已在本机 M4 Max 上通过 Rosetta 2 启动验证，实体 Intel 硬件与完整 24 小时长稳仍作为明确记录的验证边界。

## 安装

> [!IMPORTANT]
> 0.0.1 正式版使用 **Developer ID Application** 证书签名，已通过 Apple 公证并写入离线票据。打开前请校验 SHA-256。早期 ad-hoc 预发布版仍保留在原预发布标签下，继续遵循各自页面中的旧签名说明。

1. 从[同一次发布](https://github.com/SivanCola/Glint/releases/tag/v0.0.1)下载 [Universal 通用版压缩包](https://github.com/SivanCola/Glint/releases/download/v0.0.1/Glint-0.0.1-universal.zip)和 [SHA-256 校验文件](https://github.com/SivanCola/Glint/releases/download/v0.0.1/Glint-0.0.1-universal.zip.sha256)，保留原文件名，放在「下载」文件夹。GitHub 自动生成的 **Source code** 压缩包只包含源码。
2. 解压前，在「终端」运行以下命令。

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Glint-0.0.1-universal.zip.sha256
   ```

   看到 `Glint-0.0.1-universal.zip: OK` 表示文件与发布的校验值一致。校验失败请停止安装，重新下载这两个文件。
3. 退出正在运行的旧版。在「访达」中双击 ZIP，将解压出的 `Glint.app` 拖入「应用程序」，再从那里双击打开。

## 首次打开

将应用拖入「应用程序」后从那里打开。成功启动后，请看**主屏幕右上角**。操作提示会在约 5 秒后切换为实时读数。灵犀不会在程序坞或菜单栏常驻图标。

正式版应作为已公证的 Developer ID 应用通过 Gatekeeper，无需添加「仍要打开」例外。**如果系统提示应用已损坏、将损坏电脑或含有恶意软件，请停止打开，切勿绕过警告。** 请重新校验文件或从发布页重新下载。警告持续出现时，请附上提示原文、Mac 架构与 macOS 版本[反馈问题](https://github.com/SivanCola/Glint/issues)。

## 操作演示

拖动小窗，右键切换到 Mini。单击 CPU 查看最近 60 秒的趋势。开启鼠标穿透后，就能直接操作小窗下方的应用。

<p align="center"><img src="docs/media/demo.gif" width="640" alt="灵犀小窗移动、切换到 Mini、展开 CPU 趋势并开启鼠标穿透"></p>

<p align="center"><sub>在 macOS 上实录，读数来自本机实时采样，操作由脚本驱动。</sub></p>

### 窗口布局

默认三项读数和标准字号下，Mini 能将双行小窗从 260 × 58 pt 缩小到 190 × 40 pt。横排适合贴在屏幕上方，竖排适合放在其他窗口旁边。

| 标准双行 | Mini |
| :---: | :---: |
| <img src="docs/media/standard.png" width="260" alt="标准窗口显示 CPU、内存和网速"> | <img src="docs/media/mini.png" width="190" alt="Mini 窗口保留同样的三项读数"> |
| **横排** | **竖排** |
| <img src="docs/media/horizontal.png" width="371" alt="浅色横排小窗"> | <img src="docs/media/vertical.png" width="142" alt="显示 GPU 占用的竖排 Mini 小窗"> |

## 使用灵犀

- **调整小窗**　右键切换 Mini，或进入「悬浮窗设置 → 常驻指标」，选取 1 至 4 项。拖动已启用的指标，或选中后按上下方向键排序。未启用的指标按固定顺序列在下方。点「完成」保存，点「取消」放弃预览。
- **查看趋势**　单击读数查看 CPU、内存、GPU 和网络历史。下方可以查看内存压力、CPU 温度、风扇转速和磁盘占用。CPU 温度目前仅支持 M4 Max。
- **避免误操作**　「固定位置」禁止拖动，仍可点击。「鼠标穿透」让点击落在下方窗口。「隐藏悬浮窗」会暂停采集。
- **找回或退出**　从「应用程序」重新打开 `Glint.app`，即可恢复小窗、解除穿透并进入设置。右键选择「退出灵犀 · Glint」可完全退出。

### 实时趋势

| CPU | 网络 |
| :---: | :---: |
| <img src="docs/media/cpu.png" width="345" alt="过去一分钟的 CPU 占用"> | <img src="docs/media/network.png" width="345" alt="过去一分钟的上下行速率"> |

<details>
<summary>查看内存和 GPU 趋势</summary>

| 内存 | GPU |
| :---: | :---: |
| <img src="docs/media/memory.png" width="345" alt="内存占用及压力"> | <img src="docs/media/gpu.png" width="345" alt="过去一分钟的 GPU 占用"> |

</details>

### 外观与常驻指标

切换主题、调整字号和背景不透明度时，可以在桌面实时预览效果。最多选择四项常驻指标，并按使用习惯排序。

| 外观 · 深色 | 常驻指标 · 浅色 |
| :---: | :---: |
| <img src="docs/media/appearance.png" width="385" alt="深色主题下的外观设置"> | <img src="docs/media/metrics.png" width="385" alt="浅色主题下的指标选择与排序"> |

最近一分钟的读数保存在内存中。默认不写采样日志，不上传监控数据。日常监控无需管理员、辅助功能或录屏权限。登录启动与全局快捷键默认关闭。

[完整使用说明](docs/quickstart.md) · [指标计算方式](docs/m2/METRICS.md) · [测试报告](docs/m3/REPORT.md) · [开发计划](docs/IMPLEMENTATION_PLAN.md)

## 从源码构建

灵犀使用 Rust 和 Rune 开发。安装 Apple 命令行工具和 [Rust 工具链管理器 rustup](https://rustup.rs/)。项目已固定 Rust 1.99.1 和 Rune 版本。首次构建需要联网下载依赖。

```sh
git clone https://github.com/SivanCola/Glint.git
cd Glint
./tools/build-local
open dist/Glint.app
```

也可以在源码目录双击 [Run.command](Run.command) 构建并启动。本机构建同样使用临时签名。`./tools/build-local --zip` 可生成自己的压缩包及校验文件。发布页的校验值仅适用于该页提供的压缩包。

[工程目录与复测命令](docs/development.zh-CN.md) · [第三方声明](THIRD_PARTY_NOTICES.md) · [English](README.md)
