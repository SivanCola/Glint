# M2 原生复测

M2 的原始输入探针依赖旧布局，保留用于历史对照。当前源码使用 M3 的界面复测工具，旧版试用包保存在 `dist/history/m2`。在项目根目录运行。使用 Apple Silicon、已锁定的 Rust 及 Command Line Tools。GUI 复测要有空闲单屏会话，打开偏好窗口时会切换应用焦点。外部点击会按正常交互收起详情。测试脚本仅向自身应用队列发送事件，不向其他程序投递输入。截图需要执行工具有录屏权限，应用本身不需要。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
tools/build-local
codesign --verify --strict 'dist/Glint.app'
cargo run --locked --offline --release -p glint-macos --example audit
sandbox-exec -p '(version 1)(allow default)(deny iokit-open)' target/release/examples/audit
tools/m3/build-test
M3_PASSIVE_PREFS=1 python3 -B tools/m3/verify.py
```

- audit 反复创建与注销压力源，读取当前四种扩展数据。每行 open 与 closed 四个数依次代表采集器拥有的 CF 对象、IOService、SMC 连接和压力订阅。只限制测试子进程即可验证 SMC 受限时的其他数据。
- build-test 单独链接 input.m 生成 target/m2/diagnostic，随后恢复正常 release 二进制。诊断输入对象绝不链接到本地 .app。verify.py 使用临时目录，打印路径，保留截图、事件日志、采样和开销汇总。关闭所有测试窗口后应正常退出。每次使用新目录，避免混用旧记录。
- 在 65 秒展开期间，可在另一终端运行下方命令进行约 4 秒离屏 Metal 清屏测试。比较 events.log 内 Measured(Gpu) 的连续读数。进程开销包含观察期间的系统负载变化。两份日志的时钟原点不同，通过实际运行时段核对，不直接相减。

```sh
swiftc -warnings-as-errors tools/m2/load.swift -o target/m2/load
target/m2/load
```

用普通签名包复测 Mini 时，先退出旧的监控进程。新建临时配置，单独启动该实例。预热 5 秒后连续测量 60 秒，不点击窗口。记录完成后用右键退出。请勿在日常配置中启用测试日志。

```sh
profile=$(mktemp -d /tmp/rune-mini.XXXXXXXX)
echo '2 120 110 false true false false 94 255 true' > "$profile/settings"
RUNE_MONITOR_TEST_HOME="$profile" 'dist/history/m2/Rune Monitor.app/Contents/MacOS/rune-monitor' &
pid=$!
python3 tools/m1/profile.py "$pid" 60 --warmup 5
```

测量条件与限制见 [M2 验收记录](../../docs/m2/REPORT.md)。
