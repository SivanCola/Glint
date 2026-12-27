<img src="Icon/Glint.iconset/icon_128x128@2x.png" alt="灵犀 · Glint" width="112">

# 灵犀 · Glint · macOS 桌面性能悬浮窗

**M3 桌面体验版 · 构建 6**　[打开应用](dist/Glint.app) · [压缩包](dist/Glint-M3-arm64.zip) · [启动或首次构建](Run.command) · [观看两分钟演示](dist/Glint-M3.mp4) · [使用说明](docs/quickstart.md) · [开发计划](docs/IMPLEMENTATION_PLAN.md) · [验收记录](docs/m3/REPORT.md)

Rust + Rune 原生监控小窗，CPU 绘制，按需读取硬件。右键切换 Mini 或进入设置，单击任意常驻指标查看一分钟趋势。隐藏或穿透之后重新打开应用即可找回。默认无需菜单栏、辅助功能、录屏或管理员授权。

| 深色双行 | 浅色横排 | 浅色 Mini 竖排 |
| --- | --- | --- |
| ![双行](docs/m3/hud.png) | ![横排](docs/m3/line.png) | ![竖排](docs/m3/compact.png) |

七项常驻指标中任选 1–4 项排序，内存压力附在内存上。选择屏幕、四角位置、层级、全屏行为，支持只读多屏同步。更改会在实际小窗预览。登录启动和三个全局快捷键默认关闭。

## 启动与打包

在 Finder 双击 [Run.command](Run.command)。本机已有构建时直接打开，首次构建需要 Rust 1.99.1、Apple Command Line Tools 与 macOS SDK。先退出正在运行的旧版。旧入口 Run-M3.command 转到相同启动脚本。

```sh
./tools/build-local           # 编译并为本机应用临时签名
./tools/build-local --zip     # 同时生成压缩包和 SHA-256 校验文件
./Run.command                 # 启动 Glint
```

开发调试可用 `cargo run --release --locked --bin glint`。登录项使用应用包。本机构建使用临时标识 `local.glint.preview`，未公证，未对外发布。旧版用户的配置兼容与登录项说明见[使用说明](docs/quickstart.md)。

## 工程目录

| 路径 | 内容 |
| --- | --- |
| [apps/glint](apps/glint/) | 当前应用主入口、配置、采样调度，以及独立的 glint-m0 技术验证程序 |
| [crates](crates/) | glint-macos 封装系统能力，glint-metrics 负责指标和历史，glint-ui 负责 Rune 视图 |
| [Icon](Icon/README.md) | 图标原稿、PNG、多尺寸 iconset 和构建使用的 ICNS |
| [packaging](packaging/) | 应用标识、可执行文件名、版本和图标声明 |
| [tools](tools/) | 本地构建、性能测量和各阶段复测工具。当前入口见 [M3 测试](tools/m3/README.md) |
| [docs](docs/) | 交互原型、开发计划、指标口径、验收报告和截图 |
| `dist/` | 本机应用、ZIP、校验文件、演示和图标压缩包。旧版保存在 `dist/history/m0` 至 `m3` |
| `target/` | Cargo 缓存和本地复测的临时输出 |

源码和验证资料纳入 Git，`dist/`、`target/` 和开发缓存仅在本机保留。克隆后可重新构建当前应用。本地历史包、录制帧和演示不随克隆分发。整理前的源码基线为 Git 标签 `m3-build5`。

[设计原型](docs/design-v2/index.html) · [M2 指标字典](docs/m2/METRICS.md) · [M2 诊断记录](docs/m2/REPORT.md) · [M1 试用记录](docs/m1/REPORT.md)

---

## M0 历史技术验证

macOS 原生小窗技术验证。窗口内所有 CPU 数字和柱形图都是演示数据，标记为 **M0 DEMO**。独立的传感器探针可以读取真实数据，尚未与窗口连接。

| 调整布局 | 锁定 | 每秒更新 |
| --- | --- | --- |
| ![拖动左侧把手，右侧锁定](docs/m0/edit.png) | ![完全穿透](docs/m0/lock.png) | ![1 Hz 模拟](docs/m0/demo.png) |

### M0 对照试用

在 Finder 双击 [Run-M0.command](Run-M0.command)，或在项目根运行下面的命令。需要 Apple Silicon Mac、Rust 1.99.1、macOS SDK 和 Apple Command Line Tools。首次构建会下载锁定的依赖，后续可离线运行。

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

普通账户运行即可。探针依次读取 GPU、系统内存压力、M4 Max 候选温度键和风扇。没有温控写入指令。无法访问的读数单独列出。[设备记录](docs/devices.md) 说明了限制。

### 开发与复测

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

- [M0 验收报告](docs/baseline.md) 包含构建、原生交互、性能、对照试验和复测命令。
- [开发计划](docs/IMPLEMENTATION_PLAN.md) 记录 M0–M5 的分工和后续验收范围。
- `apps/glint` 管理进程及终端命令，`crates/ui` 负责 Rune 界面和窗口切换，`crates/macos` 封装只读系统接口。Swift 和 Python 仅供独立测试，应用本身使用 Rust。
- M0 暂不包含真实 CPU/内存/网速面板、配置持久化、开机启动、多屏管理和签名安装包。
