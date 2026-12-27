mod lifecycle;

use std::io::IsTerminal;
use std::process::ExitCode;

const HELP: &str = "Monitor M0 · macOS 技术验证
用法  monitor [X Y]  |  monitor --probe
面板为模拟数据。拖动左侧把手调整位置，点击 Lock 锁定。
在终端输入 edit 解锁、lock 锁定、demo 开启 1 Hz 模拟更新、
hide 隐藏、reopen 恢复、status 查看帧数、quit 退出。
--probe 只读取一次本机传感器，不显示窗口。";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [key] if key == "--probe" => {
            for line in monitor_macos::probe::report() {
                println!("{line}");
            }
        }
        [key] if key == "-h" || key == "--help" => println!("{HELP}"),
        _ => {
            let Some((x, y)) = lifecycle::position(&args) else {
                eprintln!("{HELP}");
                return ExitCode::from(2);
            };
            if std::io::stdin().is_terminal() {
                eprintln!("{HELP}");
            }
            lifecycle::run(x, y);
        }
    }
    ExitCode::SUCCESS
}
