# M4C 本机复测

在仓库根目录运行。需要已登录的 macOS 图形会话、Apple 命令行开发工具、Rust、Python 3.9 以上，以及 M4A 复测所用的 ffmpeg。所有测试启动独立进程，配置与日志留在 `target/m4c` 或临时目录。不同批次应使用新的输出目录或工作树，避免覆盖原始数据。不要将用户配置传给测试工具。

## T24 自动检查

```sh
cargo fetch --locked
tools/m4c/check
tools/m4c/build
```

工作流 [macos.yml](../../.github/workflows/macos.yml) 在 push 与 pull request 运行第一组检查。包括格式、严格 Clippy、Rust 测试、Python 分析器测试、Release 构建和 396 张固定输入截图。截图检查几何、透明区域、字形覆盖和配色差异，不能替代人工检查。窗口交互、设备、联网与长周期任务单独运行。

第二个脚本生成 `target/m4c/probe`，另行恢复普通 Release 构建。仅验证版编入 stdin 事件、原始计数器输出和进程内 Mach 端口查询。测试指令 26 的参数分别为 0 查询状态、1 冻结、2 保持全部采集器运行、3/4 模拟拒绝与恢复、5/6 模拟断网与恢复、7 输出每次采样。仅在精度对照时额外设置 GLINT_M4C_RAW，原始数据不含地址、进程列表或设备序列号。性能和长稳不逐帧写日志。

## T25 精度对照

```sh
swiftc tools/compare/volume.swift -o target/m4c/volume
target/m4c/volume 3300 > target/m4c/volume.log &
python3 -Bu tools/compare/run.py --cases idle compile video download
python3 -B tools/compare/analyze.py target/m4c/accuracy
```

每轮用 61 条时间戳形成 60 个区间。采样时用独立进程按约 40 ms 间隔记录整机 CPU、BSD 接口累计字节、内存压力及启动数据卷。额外的 Foundation 参考进程按约 250 ms 间隔读取同一卷的 NSURL 总容量和可用容量。原始记录、逐项对齐值和汇总分别为每轮的 `app/probe.log`、`reference.csv`、`aligned.csv` 和上一级的 `comparison.json`。采样时钟不连续、接口数量变化、缺少首尾边界应重新采集。

空闲指工具未额外施加载荷。编译循环生成独立 Rust 对象文件。视频由 AVPlayer 在桌面层静音循环播放本地实录。下载使用 Cloudflare 测速端点，每秒约一个 384 KiB 响应，三轮通常约 75 MB，丢弃响应数据。省略 `--cases` 时不发起下载。单大文件限速对照为 `--cases single`，如果代理提前读完文件，以物理接口实测为准。单独补测下载时使用 `--out target/m4c/chunks --cases download` 并对该目录运行分析器。

## T26 性能与启动

```sh
tools/bench/startup
python3 -Bu tools/bench/m4c.py
```

启动探针在临时目录连续启动生产包六次，首轮为新配置，后五次为热启动。记录指定 PID 的首个非空图像、首个内存样本和首个有效 CPU 增量。仅探针需要录屏权限。五轮重启后首次测量需在独立重启后的测试会话逐轮留证，不能用热启动代替。

性能脚本仅在单屏运行，默认按九个场景、三轮、每轮预热 120 秒采样 600 秒串行执行，约 5 小时 25 分。每个进程的原始计数在 `bench/<场景>-<轮次>/usage.csv`，起止窗口和订阅状态在同目录的 `result.json`。每秒读取一次 proc_pid_rusage 和 proc_pidinfo，分别记录应用、观察进程及观察器子进程的 CPU。每 15 秒采样全机 GPU。验证版不记录逐帧调试日志。Glint 的动态副本依赖 Launch Services 提供的 RUNE_CPU_FIRST=only，直接执行二进制时由测试工具从 plist 注入。显式传入 RUNE_CPU_FIRST=auto 可复查旧路径。避免让系统睡眠或在测试中改屏幕配置，发生干扰保留失败轮次后重测。缩短测试必须另存到 `--out` 指定的新目录。

## T27 兼容矩阵与独立包

```sh
tools/build-local --zip
mkdir -p dist/M4C
ditto -x -k dist/Glint-M4C-arm64.zip dist/M4C
cp dist/Glint-M4C-arm64.zip dist/Glint-M4C-arm64.zip.sha256 dist/M4C/
python3 -B tools/m4b/package.py --m4c
python3 -B tools/m4c/launch.py
python3 -B tools/m4c/restricted.py
tools/m3/build-test
RUNE_CPU_FIRST=only python3 -B tools/m4b/verify.py
RUNE_CPU_FIRST=only python3 -B tools/m4a/verify.py
RUNE_CPU_FIRST=only M3_PASSIVE_PREFS=1 python3 -B tools/m3/verify.py
```

完整玻璃用例需要支持该材质的系统。M3 用例会临时注册[测试快捷键](../m3/README.md)。权限测试只约束子进程。启动服务测试将构建 9 的 Info.plist 复制给临时诊断包，使用独立标识，检查真实视图、穿透和物理占用。构建 8 存在时，生产包用例会实测回退和恢复。详见[设备矩阵](../../tests/matrix.md)。

## T28 长稳与汇总

```sh
python3 -Bu tools/soak/run.py
# 可在另一个终端只读查看进度，或去掉 --watch 生成一次快照
python3 -B tools/m4c/report.py --watch
```

长稳实例使用桌面层、液态玻璃、整窗穿透和全采集，约每分钟取一次资源状态。每约半小时切换尺寸、注入故障、隐藏暂停、模拟睡眠再唤醒。不会让整台机器睡眠或修改系统权限。异常退出不续接旧进程。用 `--seconds 20 --out target/m4c/soak-smoke` 可先试跑一次，短测不计入 24 小时。

本地进度为 `target/m4c/STATUS.md`，汇总为 `target/m4c/results.json`。只有退出码正常、完整计时且趋势检查通过才进入人工验收。阶段报告只保留脱敏摘要，原始日志留在本机。

## 独立后台验证

从仓库根目录运行 `python3 -B tools/m4c/background.py`。需要先按上文生成验证程序、已有性能批次和精度汇总。相同工作区已有后台任务时拒绝重复启动。`--smoke` 在独立目录短测启动、故障恢复、资源采样和报告退出流程，不写入正式结果。

- 启动器比对验证程序 SHA-256、主机和 Rune 版本。只保留同时有结果文件、120 秒预热、600 秒计量及 600 条连续秒记录的轮次。预算不达标的完整轮次仍列为失败。半轮数据不拼接。长稳总是重新启动独立进程，目标 86,400 秒。
- 每批在 `~/Library/Application Support/GlintQA/` 下创建私有目录，复制必要的脚本、程序、配置和完成记录。工作区 `target/m4c/background` 是指向该批数据目录的链接。关闭 Codex、关闭终端或重新构建不改变后台副本。删除工作区 target 会移除链接，原始数据仍留在私有目录。
- 三项一次性 launchd 任务分别管理性能、长稳与报告。运行时的临时电源断言仅在接通交流电时生效，不改变系统设置，不禁用锁屏。请保留当前 macOS 登录会话。锁屏、显示器休眠、屏幕数量变化可能推迟性能计量，受影响的轮次移至 `bench/interrupted`，恢复后整轮重测。注销或重启会结束用户图形会话，不能跨进程续接长稳。没有设置开机启动。
- `STATUS.md` 约每 30 秒更新，`soak/progress.json` 约每分钟更新。性能计量每 15 秒刷新当前轮的 `usage.csv`，全部轮次汇总至 `bench/summary.json`。长稳结束记录 `soak/summary.json`。两项任务都结束后生成 `FINAL.md` 和 `results.json`，包括失败信息和首尾资源趋势。需检查实际时长和失败项，文件生成不表示自动通过发布验收。
- 批次根目录中的 `jobs.json` 列出每个任务的 launchctl 标识。用 `launchctl print <标识>` 查看该任务状态。各任务结束即退出，不自动重启。只在明确需要终止测试时使用 `launchctl bootout <标识>`。如果长稳被终止，须保留本次记录并从零重测。
