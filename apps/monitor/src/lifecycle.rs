use monitor_ui::{Command, Mode};
use std::io::BufRead;
use std::sync::mpsc;

fn command(value: &str) -> Option<Command> {
    Some(match value.trim() {
        "edit" | "reopen" => Command::Set(Mode::Edit),
        "lock" => Command::Set(Mode::Locked),
        "hide" => Command::Set(Mode::Hidden),
        "demo" => Command::Set(Mode::Demo),
        "status" => Command::Status,
        "quit" => Command::Quit,
        _ => return None,
    })
}

pub fn position(args: &[String]) -> Option<(f32, f32)> {
    match args {
        [] => Some((80., 80.)),
        [x, y] => {
            let pair = (x.parse::<f32>().ok()?, y.parse::<f32>().ok()?);
            (pair.0.is_finite() && pair.1.is_finite()).then_some(pair)
        }
        _ => None,
    }
}

pub fn run(x: f32, y: f32) {
    let (tx, rx) = mpsc::channel();
    let sender = tx.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(c) = command(&line) {
                if sender.send(c).is_err() {
                    return;
                }
            } else {
                eprintln!("edit | lock | hide | reopen | demo | status | quit");
            }
        }
        let _ = sender.send(Command::Quit);
    });
    monitor_ui::run(x, y, tx, rx);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recover_and_exit() {
        assert!(matches!(command("reopen"), Some(Command::Set(Mode::Edit))));
        assert!(matches!(command("  quit "), Some(Command::Quit)));
        assert!(command("unrecognized").is_none());
    }
    #[test]
    fn reject_invalid_coordinates() {
        assert_eq!(position(&[]), Some((80., 80.)));
        assert!(position(&["NaN".into(), "0".into()]).is_none());
        assert!(position(&["3".into()]).is_none());
    }
}
