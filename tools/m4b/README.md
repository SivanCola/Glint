# M4B 原生材质复测

从仓库根目录执行。需要 macOS 图形会话、含 macOS 26 或更新 SDK 的 Apple 开发工具、Rust、Python 3 和 ffmpeg。完整的液态玻璃路径需要 macOS 26 或更新系统，并关闭「减少透明度」「增强对比度」。脚本不更改系统设置。截取测试窗口需要终端具备录屏权限，应用本身不要求录屏权限。测试用独立配置目录，不复用个人设置。

## 原生检查

```sh
cargo fmt --all -- --check
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --release --locked --offline
tools/m3/build-test
python3 -Bu tools/m4b/verify.py
python3 -B tools/m4b/record.py
python3 -B tools/m4a/verify.py
M3_PASSIVE_PREFS=1 python3 -B tools/m3/verify.py
python3 -B tools/m4a/matrix.py
```

以上命令假设 Rust 依赖已缓存。首次在联网环境运行可先执行 `cargo fetch --locked`。按顺序运行，避免窗口失去焦点。M3 回归会临时注册测试快捷键，详见 [M3 说明](../m3/README.md)。M4A 截图矩阵只覆盖经典和极简透明。

- `verify.py` 调用 `target/m3/diagnostic`，在应用内投递事件。检查实际 AppKit 类名、样式、窗口坐标、根视图和材质对象身份。每个窗口最多一个可见材质。截图位于 `target/m4b/shots`。
- 仅诊断包包含 `probe.m`。输入 -11 打印窗口树，-12 覆盖磨砂、液态玻璃、减少透明度、增强对比度的能力位（1、2、4、8），-13 指定区域和失败类型。区域 0、1、2 为主窗、详情、设置，其余为副本。失败类型 0 覆盖该区域所有玻璃，4 只覆盖通透。输入 -13 -1 -1 清除故障。
- `record.py` 每秒截取四帧，只合成被测小窗与测试背景窗口，使用 ffmpeg 输出 14 秒的 `target/m4b/materials.mp4`。未采集整个桌面或音频。

## 生产包与资源采样

```sh
./tools/build-local --zip
mkdir -p dist/M4B
ditto -x -k dist/Glint-M4B-arm64.zip dist/M4B
cp dist/Glint-M4B-arm64.zip dist/Glint-M4B-arm64.zip.sha256 dist/M4B/
python3 -Bu tools/m4b/package.py
python3 -Bu tools/m4b/profile.py
```

构建命令更新 `dist/Glint.app`，保留各阶段独立副本。生产包脚本检查 Apple Silicon 压缩包、签名、版本、Mini 窗口位置及尺寸，并从临时目录分别启动经典、强制旧材质、禁用材质及正常模式。对照 `target/m4b/package` 下四张图，确认 off 与 classic 同底色，legacy 为磨砂，glass 恢复通透。有 `dist/M4A/Glint.app` 时再运行一次构建 7，恢复备份后重启构建 8。

采样前退出其他测试进程，确认没有设置 `RUNE_SYSTEM_MATERIAL`。每种材质单独启动进程，预热 5 秒后每秒取样，持续 12 秒。`target/m4b/profile.json` 的每行数组依次为单调时钟秒、进程 CPU 秒、物理占用字节、进程能量计数 nJ、中断唤醒次数、WindowServer CPU 秒、整机 GPU 利用率百分比。只能用于排查明显回归。

## 仍需真机验收

1. 在 macOS 14、15 执行生产包测试，确认常规和通透均回退为磨砂，设置保留原选择。在支持的系统重新载入同一份配置检查恢复。
2. 接入不同缩放比例的外屏，开启所有屏幕显示，移动主窗、隐藏再找回、断开再接入。每步确认副本不拦截点击，位置逐屏保存，主题与材质同步。
3. 在允许修改辅助功能设置的测试机开启并恢复「减少透明度」和「增强对比度」，验证已打开的详情、设置、主窗及副本同步变化。检查浅色和深色壁纸、密集文字和动态图像下的读数。
