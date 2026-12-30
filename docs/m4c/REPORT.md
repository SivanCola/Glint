# 灵犀 Glint · M4C 构建 9

2026-12-28 · 0.1.0 · Apple Silicon · Mac16,5 · macOS 27.3.1 · Rust 1.99.1 · Rune fe9b5cf

[开发计划](../IMPLEMENTATION_PLAN.md) · [复测步骤](../../tools/m4c/README.md) · [M4B 基线](../m4b/REPORT.md)

## 本地试用与回退

这是 [Glint 0.1.0 M4C 预发布版](https://github.com/SivanCola/Glint/releases/tag/v0.1.0-m4c.9)。发布附件为 `Glint-M4C-arm64.zip` 及同名 `.sha256` 文件，校验值为 `06d5a9deea50108a99817de52ea6b99929d530b876dda6a4837662b58d97cb0d`。预发布包使用本地 ad-hoc 签名，未进行 Developer ID 签名或公证。安装前请按 [README](../../README.zh-CN.md#安装) 校验下载文件，并按[首次打开说明](../../README.zh-CN.md#首次打开)处理 macOS 警告。

本文保留构建 9 的历史证据。后续正式版 `v0.0.1` 改为 Developer ID 签名、Apple 公证并附票的 Universal 2 包，具体下载与验证方式见 [v0.0.1 发布说明](../releases/v0.0.1.md)。

版本 9 保留 v4 配置和现有界面，优化多屏副本的渲染策略。正式包不包含测试输入和故障注入入口。出现异常可以先关闭副本，或退出后打开 `dist/M4B/Glint.app`。降级前备份 Application Support 中 Glint 或沿用的 RuneMonitor 目录下的 settings 与 settings.bak。已在隔离目录验证构建 9 → 8 → 9、Mini 窗口位置和玻璃偏好的恢复。

## 验收进度

| 项目 | 本机构建的证据 | 仍需核对 |
| --- | --- | --- |
| T24 回放与 CI | 60 个 Rust 测试、4 个对照分析器测试、396 张固定截图，格式、Clippy 和 Release 构建通过 | PR 的远程验证结果发布后更新 |
| [T25 精度](../accuracy.md) | 四场景各三轮，保留参考值、误差及缺样率 | 其他机型不外推 |
| [T26 性能](../perf.md) | 27 轮均已执行，14 轮通过。显示器熄灭后应用停止提交界面帧，测试器将后续 13 个可见场景判为 `no updates` | 保持显示器点亮的有效轮次，以及五次重启后首启 |
| [T27 兼容性](../../tests/matrix.md) | M3、M4A、M4B 分别通过 6、3、39 组原生检查，子进程 IP 及 IOKit 限制验证通过 | 旧系统、无风扇机型、物理双屏和干净账户 |
| [T28 长稳](../soak.md) | 单进程运行 10.78 小时并完成 22 次故障恢复循环，未发现资源持续增长。系统窗口列表变空后测试器停止进程 | 修复验证器对锁屏和显示睡眠的处理后完成 24 小时 |

构建基线为 752bee0 加 M4A 至 M4C 变更。已修复多个并行配置测试在同一时钟刻度争用目录的问题。调试测试二进制链接仍提示异常展开信息超过紧凑编码范围，Release 构建未出现。原始日志保存在本机 `target/m4c`。T26 和 T28 尚未完成，因此本版本只作为预发布版提供，不代表 M4C 或 M5 正式发布验收通过。
