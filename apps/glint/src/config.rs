use glint_macos::events::Event;
use glint_ui::v2::Preferences;
use std::os::unix::{fs::PermissionsExt, io::AsRawFd, net::UnixDatagram};
use std::sync::mpsc::Sender;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn decode(s: &str) -> Option<Preferences> {
    let fields: Vec<_> = s.split_whitespace().collect();
    let mut p = Preferences::default();
    let values = match fields.as_slice() {
        ["1", v @ ..] => v,
        ["2", v @ .., mask, mini] => {
            p.metrics = mask.parse().ok()?;
            p.mini = mini.parse().ok()?;
            v
        }
        [
            "3",
            v @ ..,
            mask,
            mini,
            layout,
            theme,
            font,
            shown,
            order,
            interval,
            interface,
            level,
            spaces,
            full,
            mirror,
            corner,
            display,
            rx,
            ry,
            a,
            b,
            c,
        ] => {
            p.metrics = mask.parse().ok()?;
            p.mini = mini.parse().ok()?;
            p.layout = layout.parse().ok()?;
            p.theme = theme.parse().ok()?;
            p.font = font.parse().ok()?;
            p.shown = shown.parse().ok()?;
            p.order = order
                .split(',')
                .map(str::parse)
                .collect::<Result<Vec<_>, _>>()
                .ok()?
                .try_into()
                .ok()?;
            p.interval = interval.parse().ok()?;
            p.interface = interface.parse().ok()?;
            p.level = level.parse().ok()?;
            p.spaces = spaces.parse().ok()?;
            p.full = full.parse().ok()?;
            p.mirror = mirror.parse().ok()?;
            p.corner = corner.parse().ok()?;
            p.display = display.parse().ok()?;
            if *rx != "-" || *ry != "-" {
                let x = rx.parse().ok()?;
                let y = ry.parse().ok()?;
                if !(0.0..=1.).contains(&x) || !(0.0..=1.).contains(&y) {
                    return None;
                }
                p.relative = Some((x, y));
            }
            p.keys = [a.parse().ok()?, b.parse().ok()?, c.parse().ok()?];
            let mut order = p.order;
            order.sort_unstable();
            if order != [0, 1, 2, 4, 5, 6, 7]
                || p.layout > 2
                || p.theme > 2
                || p.font > 2
                || p.shown & 8 != 0
                || !(1..=4).contains(&p.shown.count_ones())
                || !matches!(p.interval, 1 | 2 | 5)
                || p.level > 2
                || p.corner > 4
                || p.keys
                    .iter()
                    .any(|&k| k != 0 && (k & !0x1bff != 0 || k & 0x1900 == 0 || k & 255 > 127))
            {
                return None;
            }
            v
        }
        _ => return None,
    };
    let [x, y, fixed, snap, pass, hotkey, opacity] = values else {
        return None;
    };
    let (x, y) = (x.parse::<f64>().ok()?, y.parse::<f64>().ok()?);
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    p.position = Some((x, y));
    p.opacity = opacity.parse().ok()?;
    if !(35..=100).contains(&p.opacity) {
        return None;
    }
    p.fixed = fixed.parse().ok()?;
    p.snap = snap.parse().ok()?;
    p.pass = pass.parse().ok()?;
    if hotkey.parse::<bool>().ok()? {
        p.keys[0] = 0x182e;
    }
    Some(p)
}
fn encode(p: &Preferences) -> String {
    let (x, y) = p.position.unwrap_or((0., 0.));
    let (a, b) = p.relative.map_or(("-".into(), "-".into()), |(a, b)| {
        (a.to_string(), b.to_string())
    });
    let order = p.order.map(|n| n.to_string()).join(",");
    let keys = p.keys.map(|n| n.to_string()).join(" ");
    format!(
        "3 {x} {y} {} {} {} false {} {} {} {} {} {} {} {order} {} {} {} {} {} {} {} {} {a} {b} {keys}\n",
        p.fixed,
        p.snap,
        p.pass,
        p.opacity,
        p.metrics,
        p.mini,
        p.layout,
        p.theme,
        p.font,
        p.shown,
        p.interval,
        p.interface,
        p.level,
        p.spaces,
        p.full,
        p.mirror,
        p.corner,
        p.display
    )
}
pub fn profile(base: &Path, id: u32, global: Preferences) -> Preferences {
    let mut p = fs::read_to_string(base.join(format!("screen-{id}")))
        .ok()
        .and_then(|s| decode(&s))
        .filter(|p| p.display == id)
        .unwrap_or(Preferences {
            display: id,
            position: None,
            relative: None,
            corner: 2,
            ..global
        });
    p.keys = global.keys;
    p.login = global.login;
    p.pass = global.pass;
    p.mirror = global.mirror;
    p
}
pub fn load(base: &Path) -> (Preferences, &'static str) {
    for (file, msg) in [("settings", ""), ("settings.bak", "配置已从备份恢复")] {
        if let Ok(s) = fs::read_to_string(base.join(file))
            && let Some(p) = decode(&s)
        {
            return (p, msg);
        }
    }
    let message = if base.join("settings").exists() {
        "配置无法读取，已恢复默认"
    } else {
        "点击看趋势 · 拖动移动 · 右键设置"
    };
    (Preferences::default(), message)
}
pub fn save(base: &Path, p: &Preferences) -> io::Result<()> {
    let text = encode(p);
    if p.display != 0 {
        fs::write(base.join(".display-next"), &text)?;
        fs::rename(
            base.join(".display-next"),
            base.join(format!("screen-{}", p.display)),
        )?;
    }
    let file = base.join("settings");
    if let Ok(old) = fs::read_to_string(&file)
        && decode(&old).is_some()
    {
        if text == old {
            return Ok(());
        }
        fs::write(base.join(".backup"), old)?;
        fs::rename(base.join(".backup"), base.join("settings.bak"))?;
    }
    fs::write(base.join(".next"), &text)?;
    fs::rename(base.join(".next"), file)?;
    if !base.join("settings.bak").exists() {
        fs::write(base.join("settings.bak"), text)?;
    }
    Ok(())
}

// Reuse an existing profile and its single-instance lock in place.
fn profile_root(support: &Path) -> PathBuf {
    let glint = support.join("Glint");
    let legacy = support.join("RuneMonitor");
    if !glint.is_dir() && legacy.is_dir() {
        legacy
    } else {
        glint
    }
}
pub fn directory() -> io::Result<PathBuf> {
    let path = if let Some(p) =
        std::env::var_os("GLINT_TEST_HOME").or_else(|| std::env::var_os("RUNE_MONITOR_TEST_HOME"))
    {
        PathBuf::from(p)
    } else {
        let support = PathBuf::from(std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?)
            .join("Library/Application Support");
        profile_root(&support)
    };
    fs::create_dir_all(&path)?;
    Ok(path)
}

// Keep one owner per profile. Launch Services normally delivers on_reopen;
// this also covers a direct second executable launch or two simultaneous opens.
pub fn claim(base: &Path, tx: Sender<Event>) -> io::Result<Option<fs::File>> {
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(base.join("instance.lock"))?;
    let socket = base.join("open.sock");
    // SAFETY: live file descriptor; the open descriptor holds the advisory lock.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let err = io::Error::last_os_error();
        if err.kind() != io::ErrorKind::WouldBlock {
            return Err(err);
        }
        let client = UnixDatagram::unbound()?;
        for _ in 0..30 {
            if client.send_to(b"open", &socket).is_ok() {
                return Ok(None);
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        return Err(io::Error::other("could not contact active Glint instance"));
    }
    if let Ok(meta) = fs::symlink_metadata(&socket) {
        use std::os::unix::fs::FileTypeExt;
        if !meta.file_type().is_socket() {
            return Err(io::Error::other("unexpected file at instance socket path"));
        }
        fs::remove_file(&socket)?;
    }
    let listener = UnixDatagram::bind(&socket)?;
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))?;
    std::thread::spawn(move || {
        let mut bytes = [0; 16];
        while let Ok(n) = listener.recv(&mut bytes) {
            if &bytes[..n] == b"open" && tx.send(Event::Reopen).is_err() {
                break;
            }
        }
    });
    Ok(Some(lock))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_input() {
        for s in [
            "",
            "2 0 1 false true false true 85",
            "1 NaN 1 false true false true 85",
            "1 0 1 false true true false 0",
        ] {
            assert!(decode(s).is_none());
        }
    }
    #[test]
    fn migrate_and_toggle() {
        let p = decode("1 10 42 true true false false 94").unwrap();
        assert_eq!(p.metrics, u8::MAX);
        let q = decode("2 10 42 true true false false 94 0 false").unwrap();
        assert_eq!(q, Preferences { metrics: 0, ..p });
        assert!(decode("2 10 42 true true false false 94 256 true").is_none());
    }
    #[test]
    fn v3_round_trip() {
        let p = Preferences {
            position: Some((-620., 231.)),
            relative: Some((0.15, 0.32)),
            display: 8,
            layout: 2,
            theme: 2,
            level: 1,
            interval: 5,
            keys: [0x182e, 0x1804, 0],
            ..Default::default()
        };
        assert_eq!(decode(&encode(&p)), Some(p));
        assert!(decode(&encode(&Preferences { shown: 0, ..p })).is_none());
        assert!(decode(&encode(&Preferences { order: [1; 7], ..p })).is_none());
        assert_eq!(
            decode("1 -10 55 false true false true 94").unwrap().keys[0],
            0x182e
        );
    }
    #[test]
    fn choose_profile_without_copying() {
        let base = std::env::temp_dir().join(format!(
            "glint-profile-{}-{}",
            std::process::id(),
            glint_macos::counters::now().as_nanos()
        ));
        fs::create_dir(&base).unwrap();
        assert_eq!(profile_root(&base), base.join("Glint"));
        fs::create_dir(base.join("RuneMonitor")).unwrap();
        assert_eq!(profile_root(&base), base.join("RuneMonitor"));
        fs::create_dir(base.join("Glint")).unwrap();
        assert_eq!(profile_root(&base), base.join("Glint"));
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn recover() {
        let dir = std::env::temp_dir().join(format!(
            "rm-config-{}-{}",
            std::process::id(),
            glint_macos::counters::now().as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let p = Preferences {
            position: Some((200., 100.)),
            fixed: true,
            metrics: 37,
            mini: true,
            ..Default::default()
        };
        save(&dir, &p).unwrap();
        assert_eq!(load(&dir).0, p);
        fs::write(dir.join("settings"), "broken").unwrap();
        assert_eq!(load(&dir).0, p);
        assert!(!load(&dir).1.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
