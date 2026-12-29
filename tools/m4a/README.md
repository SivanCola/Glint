# M4A 复测

从仓库根目录运行。Rust 依赖已缓存时可离线执行。脚本使用 Python 3 和 Apple 命令行工具，原生窗口颜色比较还需要 ffmpeg。截屏权限只用于验证程序，监控应用不依赖此权限。

## 基础检查与画面

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
python3 -B tools/m4a/matrix.py
open target/m4a/matrix/index.html
```

索引中的图像来自开启 snapshots 特性的 Rune 示例。第一组为六配色、两种材质、三种布局、两种明暗、标准与 Mini、1× 与 2× 的 288 个组合。第二组以灵犀配色输出 96 个补充样本，覆盖缺样、三位温度、五位风扇转速、严重压力及大小字号。检查脚本验证尺寸、配色输出差异、透明像素与文字覆盖，不能代替人工检查重叠和可读性。差异模式仅列有对应 M3 基线的样本，使用相同尺寸的两张图逐像素比较。M3 原始基线保留在 docs/m3/matrix。

## 原生窗口

```sh
tools/m3/build-test
python3 -B tools/m4a/verify.py
M3_PASSIVE_PREFS=1 python3 -B tools/m3/verify.py
```

在空闲图形会话逐项运行。M3 工具会临时注册测试快捷键，详见 [M3 说明](../m3/README.md)。M4A 用例启动独立诊断进程，使用冲突的两份旧屏幕配置。通过应用内事件回放显示器变化与系统明暗，不修改系统偏好。截图仅按测试进程窗口号保存至 target/m4a/native。比较主窗和副本背景像素，检查取消、保存重试、恢复经典、切屏重启以及穿透找回。脚本会在测试目录短暂创建名为 .next 的目录，模拟写入失败。不要在真实偏好目录执行故障注入。

## 候选包与降级

```sh
./tools/build-local --zip
python3 -B tools/m4a/package.py
```

回退验证需要 dist 下的 M3 构建 6 与 M4A 构建 7 的 Apple 芯片版 ZIP 和对应校验文件。M3 包可从 [M3 预发布页](https://github.com/SivanCola/Glint/releases/tag/v0.1.0-m3.6)取得。脚本逐一校验、解压、检查签名和构建号，在临时目录中用新版迁移、旧版读取归档、新版重启。旧包、编译输出和临时配置不随源码分发。

## 外接显示器补测

1. 用两块不同缩放倍率的屏幕，设置不同位置。启用同步副本，依次预览深海和极简透明，检查副本随之变化，仍只读并穿透。
2. 在未保存时拖动换屏，再从设置页切屏。分别取消与保存。重启后确认各屏位置独立，已保存的主题一致。
3. 断开当前交互屏，在内置屏修改配色，接回后核对原位置与新配色。再试更换主屏、睡眠恢复和全屏空间切换，确认只有一个交互窗。
4. 在明暗壁纸上分别查看极简模式，检查透明区域与文字附近的点击、拖动、右键、固定和穿透。保留失败条件和屏幕参数，不用模拟记录代替真机结果。
