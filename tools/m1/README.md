# M1 本机验收工具

以下命令从工作区根运行。测试账号需已登录图形桌面。正常使用只需双击应用，所有输入注入和采样日志功能都只用于本机验证。

## 构建和基础检查

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
tools/build-local
codesign --verify --strict 'target/m1/Rune Monitor.app'
```

## 独立下层窗口

请在空闲的单屏测试会话运行。探针会短暂接管鼠标并在下层文本窗口插入测试字符。没有输入权限时返回 77，不自动请求权限。测试用独立临时配置，按屏幕窗口顺序和前台焦点检查点击位置。操作期间勿打开其他窗口。

```sh
swiftc -warnings-as-errors tools/m1/input.swift -o target/m1/input
target/m1/input target/release/rune-monitor
target/m1/input target/release/rune-monitor --pass
```

## 数据对照

关闭已有的试用版再执行。下面的环境变量只作用于测试实例。使用临时路径可避免让启动服务从受保护的桌面目录读写测试数据。不更改代理、网络、休眠策略或其他应用设置。

```sh
profile=$(mktemp -d /tmp/monitor-check.XXXXXXXX)
clang -O2 -Wall -Werror tools/m1/reference.c -o target/m1/reference
target/m1/reference 1820 > "$profile/ref.csv" &
open -gn --env "RUNE_MONITOR_TEST_HOME=$profile" --env "RUNE_MONITOR_TRACE=$profile/trace.csv" 'target/m1/Rune Monitor.app'
wait
python3 tools/m1/compare.py "$profile" > "$profile/results.json"
```

默认应用不写采样历史。测试模式仅在路径不存在时创建日志，用 Unix 秒、CPU 百分比、内存估算百分比、下载和上传 B/s、累计绘制次数六列记录。预热或读数缺失使用 -1。独立参考程序从 host_statistics、host_statistics64 和 getifaddrs 读取，入口与生产采样器分开。按 60 秒切段，就近匹配窗口起止点，超过 550 ms 拒绝对比。参考网卡计数为 32 位，逐秒处理回绕。只在物理接口集合稳定的场景比较总量。

`python3 tools/m1/profile.py PID 60 --warmup 10` 可观测当前场景的单核 CPU、进程物理内存、RSS 和唤醒。脚本复用 M0 的 Darwin 读取接口。必要时增加采样时长。实验结束用右键退出，穿透时再次打开同一应用后在设置中退出。临时目录由测试人员保留用于排查，原始样本不加入版本库。
