# 灵犀 · Glint 开发指南

[English](../README.md) · [中文介绍及安装说明](../README.zh-CN.md)

## 启动与打包

在 Finder 双击 [Run.command](../Run.command)。本机已有构建时直接打开，首次构建需要 Rust 1.99.1、Apple Command Line Tools 与 macOS SDK。先退出正在运行的旧版。旧入口 Run-M3.command 转到相同启动脚本。

```sh
./tools/build-local           # 编译并为本机应用临时签名
./tools/build-local --zip     # 同时生成压缩包和 SHA-256 校验文件
./Run.command                 # 启动 Glint
```

开发调试可用 `cargo run --release --locked --bin glint`。登录项使用应用包。应用包使用正式标识 `com.sivancola.glint`；未设置签名身份的本机构建仍为 ad-hoc 测试包，不应当作公证版本分发。旧版用户的配置兼容与登录项说明见[使用说明](../docs/quickstart.md)。

## 持续集成

[Glint CI](../.github/workflows/ci.yml) 在每个 PR 和推送到 `main` 时运行。单个 Apple 芯片 macOS 任务按顺序检查格式、运行 Clippy、测试并编译整个工作区。以仓库的 `rust-toolchain.toml` 和 `Cargo.lock` 为准。同一 PR 有新提交时会取消旧任务。

发布 GitHub Release（含预发布版）或在 Actions → Glint CI → Run workflow 手动运行时，检查通过后还会执行 `./tools/build-local --zip`。在运行页面下载 `Glint-macOS-arm64`，解压后可取得应用 ZIP 和 SHA-256 文件，保留 14 天。工作流仅有读取仓库内容的权限，发布页附件仍由维护者管理。

拖拽动画的逐帧测试随单元测试执行。真实窗口交互、传感器读数、性能和功耗仍需按[本机复测说明](../tools/m3/README.md)验证。

## 工程目录

| 路径 | 内容 |
| --- | --- |
| [apps/glint](../apps/glint/) | 当前应用主入口、配置、采样调度，以及独立的 glint-m0 技术验证程序 |
| [crates](../crates/) | glint-macos 封装系统能力，glint-metrics 负责指标和历史，glint-ui 负责 Rune 视图 |
| [Icon](../Icon/README.md) | 图标原稿、PNG、多尺寸 iconset 和构建使用的 ICNS |
| [packaging](../packaging/) | 应用标识、可执行文件名、版本和图标声明 |
| [tools](../tools/) | 本地构建、性能测量和各阶段复测工具。当前入口见 [M3 测试](../tools/m3/README.md) |
| [docs](../docs/) | 交互原型、开发计划、指标口径、验收报告和截图 |
| `dist/` | 本机应用、ZIP、校验文件、演示和图标压缩包。旧版保存在 `dist/history/m0` 至 `m3` |
| `target/` | Cargo 缓存和本地复测的临时输出 |

源码和验证资料纳入 Git，`dist/`、`target/` 和开发缓存仅在本机保留。克隆后可重新构建当前应用。本地历史包、录制帧和演示不随克隆分发。整理前的源码基线为 Git 标签 `m3-build5`。

[设计原型](../docs/design-v2/index.html) · [M2 指标字典](../docs/m2/METRICS.md) · [M2 诊断记录](../docs/m2/REPORT.md) · [M1 试用记录](../docs/m1/REPORT.md)

---

## M0 历史技术验证

macOS 原生小窗技术验证。窗口内所有 CPU 数字和柱形图都是演示数据，标记为 **M0 DEMO**。独立的传感器探针可以读取真实数据，尚未与窗口连接。

| 调整布局 | 锁定 | 每秒更新 |
| --- | --- | --- |
| ![拖动左侧把手，右侧锁定](../docs/m0/edit.png) | ![完全穿透](../docs/m0/lock.png) | ![1 Hz 模拟](../docs/m0/demo.png) |

### M0 对照试用

在 Finder 双击 [Run-M0.command](../Run-M0.command)，或在项目根运行下面的命令。需要 Apple Silicon Mac、Rust 1.99.1、macOS SDK 和 Apple Command Line Tools。首次构建会下载锁定的依赖，后续可离线运行。

```sh
./Run-M0.command
```

用左侧六个点拖动，点击右侧 Lock 锁定。面板不接收键盘输入，在启动它的终端输入下列命令后回车即可控制。关闭标准输入会退出程序。

| 命令 | 操作 |
| --- | --- |
| `edit` 或 `reopen` | 恢复显示，解锁并显示把手 |
| `lock` | 显示静态面板，所有区域鼠标穿透 |
| `demo` | 进入锁定状态，每秒更新一次模拟数字和图形 |
| `hide` | 隐藏并停止更新 |
| `status` | 输出当前模式、累计绘制帧数、原生窗口 ID 和渲染器 |
| `quit` | 退出 |

启动参数可指定主屏左上角坐标，单位为逻辑点，例如 `./Run-M0.command 120 80`。本阶段只验证同一次运行内的位置保持。要在同一视图上回退到全 Metal 方式，运行 `MONITOR_METAL_ONLY=1 ./Run-M0.command`。每次启动命令会启动新的验证进程，避免把它当成解锁命令。

### 读取硬件

```sh
./Run-M0.command --probe
```

普通账户运行即可。探针依次读取 GPU、系统内存压力、M4 Max 候选温度键和风扇。没有温控写入指令。无法访问的读数单独列出。[设备记录](../docs/devices.md) 说明了限制。

### 开发与复测

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

- [M0 验收报告](../docs/baseline.md) 包含构建、原生交互、性能、对照试验和复测命令。
- [开发计划](../docs/IMPLEMENTATION_PLAN.md) 记录 M0–M5 的分工和后续验收范围。
- `apps/glint` 管理进程及终端命令，`crates/ui` 负责 Rune 界面和窗口切换，`crates/macos` 封装只读系统接口。Swift 和 Python 仅供独立测试，应用本身使用 Rust。
- M0 暂不包含真实 CPU/内存/网速面板、配置持久化、开机启动、多屏管理和签名安装包。
