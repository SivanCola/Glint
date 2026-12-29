# M0 设备与权限记录

2026-12-27，Mac16,5，Apple M4 Max，64 GiB，macOS 27.2.1 (26B131)，arm64。运行非沙盒命令行 Release 程序，用当前普通用户身份读取，无提权、无传感器写入、无常驻辅助进程。

| 探测项 | 读取路径 | 结果及限制 |
| --- | --- | --- |
| GPU | IOKit 首个 IOAccelerator，PerformanceStatistics 字典 | 可读 Device Utilization %。首测 20%，复测 22%。只验证当前单 GPU，未验证多设备选择及采样准确度 |
| 内存压力 | sysctl kern.memorystatus_vm_pressure_level | 可读取原始等级，探针两次均读到 2，映射为警告。这里仅验证单次读取，事件订阅、恢复和压力变化属于后续任务 |
| CPU 温度候选 | AppleSMC，先查键元数据，再按宽度读数 | 12 个 M4 系列候选键中 9 个可读，3 个读元数据失败。没有确认核心拓扑，不能将它们直接宣称为 9 个 CPU 核心温度 |
| 风扇 | AppleSMC 的 FNum 和 F0Ac、F1Ac | 两只风扇。第一次分别为 3833.2 和 4111.6 RPM，后续值变化见原始记录。无风扇与零转速使用不同状态 |
| 窗口 | CoreGraphics 指定窗口 ID 的边界查询 | 仅读自身面板坐标，用于在拖动后切换渲染方式。不枚举其他应用，不读取画面 |

可读温度键为 `Te05`、`Te0S`、`Tp01`、`Tp05`、`Tp09`、`Tp0D`、`Tp0Y`、`Tp0b`、`Tp0e`。失败的 `Te09`、`Te0H`、`Tp0V` 在两次探测中均返回 SMC 结果 0x84，内核调用返回 0。缺失值不补零。系统负载随时变化，以上瞬时值只用于确认可读性。

原始记录见[首次读取](m0/probe.txt)和[复测](m0/probe-repeat.txt)。候选键来源为 [Lemon M4 列表](https://github.com/Tencent/lemon-cleaner/blob/2ed3d0444719c974ed9599dc78de095322cb60a8/Tools/LemonDaemon/LemonDaemon/Monitor/SMC/CmcTemperature.m#L38)。SMC 协议与 GPU 驱动属性无稳定跨版本保证。传感器键表只对本次识别出的 M4 Max 启用，其他机型返回未验证。

## 拒绝访问测试

下面的命令只限制子进程。测试时由操作系统拒绝打开 IOKit 用户连接，未修改系统权限设置。

```sh
sandbox-exec -p '(version 1)(allow default)(deny iokit-open)' target/release/glint-m0 --probe
```

[实际输出](m0/deny.txt) 包括 SMC 的 IOServiceOpen 0xe00002e2、有效 GPU 读数和压力等级。进程正常结束。该测试覆盖一次性诊断的部分失败。真实 App Sandbox、签名、公证、无风扇实机及 Intel 仍未测。任何读取失败都不得作为申请管理员权限的理由。

## 后续兼容验收

1. 对支持范围内每台机器记录系统版本、芯片、风扇数量、键名、数据类型及读取错误，不收集序列号。
2. 同时读取参考工具和原始键，比较相同传感器、相同时间窗的数据。分别验证平均温度和当次最高温度。
3. 在无风扇和缺少 GPU 字段的环境里验证不可用文案，在睡眠唤醒后重新建立连接。退出或访问失败时确认 IOKit 连接、CF 对象、端口均释放。

## M4C 构建 9 复测

2026-12-28，Mac16,5，Apple M4 Max，64 GiB，macOS 27.3.1 (26C91)，arm64。内置 3456 × 2234 面板，AppKit 报告最高 120 Hz，接交流电。只有一台物理显示器。配置文件和测试日志使用独立目录，未导出网卡地址、个人进程名称或设备序列号。

- 原生测试实际创建主窗和副本。两屏拓扑、系统限制和通知由诊断包注入，实际的 AppKit 挂载、鼠标穿透属性、窗口层级、关闭与恢复由脚本检查。
- macOS 沙盒仅作用于测试子进程。禁止 IOKit 打开时两项 SMC 读数均为 Denied，GPU、内存压力和磁盘仍能返回。正常与受限各 50 轮，采集器持有的 CF 对象、IOService、SMC 连接、压力订阅在每轮结束后均为零。
- 限制 IP 外连用本地连接被拒作为对照。物理接口仍能提供本机计数，另在应用内部注入接口缺失并验证恢复后的第一帧重新预热。
- 本地压缩包仅为 ad-hoc 签名。未执行公证、首次互联网下载或全新用户的 Gatekeeper 测试。详细覆盖和后续真机要求见[兼容矩阵](../tests/matrix.md)。
