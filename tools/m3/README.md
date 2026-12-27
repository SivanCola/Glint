# M3 复测

从项目根目录运行。诊断构建只在临时目录使用测试偏好。GUI 用例需要空闲的 macOS 图形会话，避免在输入工作内容时运行。验证程序不修改系统登录项、不锁屏、不令系统睡眠、不调整真实显示器。冲突测试期间会短暂独占 Control + Option 加 M、H、P、N 组合键，退出后释放。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
tools/m3/matrix
tools/m3/build-test
M3_PASSIVE_PREFS=1 python3 -B tools/m3/verify.py
tools/build-local
codesign --verify --strict 'dist/Glint.app'
```

- matrix 只为截图例程启用 Rune 的快照工具。以实际 HUD 视图绘制 48 张固定输入 PNG。文件名依次表示布局（0 双行、1 横排、2 竖排）、主题（0 深、1 浅）、样本和缩放。normal 和 mini 含 100% 与内存警告，large 含三位温度和五位转速，missing 使用 42% 不透明度与缺样。默认应用不包含样本。
- build-test 只为 target/m3/diagnostic 打开 desktop-test。input.m 从标准输入读取本进程事件。屏幕、系统通知、登录项反馈通过测试适配器回放，快捷键用系统独占注册。M3_PASSIVE_PREFS 使设置页忽略真实鼠标，避免抢焦点。退出检查后恢复正常构建。打包只使用默认特性。
- verify.py 通过独立测试配置验证旧格式读取、草稿撤销、重启、采样间隔、网卡、顺序、层级、断开和接回屏幕、快捷键冲突与重绑、穿透和再次启动。脚本打印本次临时目录，保留日志供检查。重跑时使用新目录。

## 前台焦点

```sh
swiftc -warnings-as-errors tools/m3/focus.swift -o target/m3/focus
python3 -B tools/m3/focus.py
```

依次启动独立的 TextEdit、Terminal 和 Google Chrome 测试实例，使用临时文本、只输出测试文字的命令和本地 HTML。Chrome 使用独立用户目录。每次确认是新进程后检查焦点，只向监控应用投递操作。请等待测试自行关闭临时窗口。该用例检查前台应用身份，跨进程鼠标穿透和键盘输入用例另见 [M1 工具](../m1/README.md)。

## 两分钟演示

```sh
python3 -B tools/m3/record.py
tools/m3/render-demo /tmp/m3-desktop.XXXXXXXX
```

第二行使用第一行打印的实际目录。本机原始帧也已归档，可用 `tools/m3/render-demo dist/history/m3/recording` 重新生成 `dist/Glint-M3.mp4`。需提前赋予录制工具截屏权限并安装 ffmpeg。仅按测试进程窗口号采集，系统桌面和其他应用画面不入片。按每秒两组采集，Swift 绘制标题和示意工作区，ffmpeg 编码 24 fps。若切换空间时捕获的表面临时消失，会使用最近的后续有效画面，主动隐藏段保留空白。

## 专项验收

使用独立机器或测试账户，逐项记录操作前后窗口、焦点、系统权限和采样时间。登录项要在系统设置确认注册、允许、拒绝、撤销，并注销后再次登录。外接屏放到主屏左右两侧，改变缩放和主屏，各拔插 10 次。真实全屏、Spaces、锁屏和睡眠也各做 10 轮。观察重连的相对位置、重复窗口、唤醒预热和快捷键可用性。上述专项尚未在本机全部执行。
