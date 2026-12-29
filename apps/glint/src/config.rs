use glint_macos::events::Event;
use glint_ui::v2::{GlassStyle, Material, Palette, Preferences};
use std::collections::BTreeMap;
use std::os::unix::{fs::PermissionsExt, io::AsRawFd, net::UnixDatagram};
use std::sync::mpsc::Sender;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn decode(s: &str) -> Option<Preferences> {
    let mut p = Preferences::default();
    let mut fields: Vec<_> = s.split_whitespace().collect();
    if fields.first() == Some(&"4") {
        // Only the new, named options are optional. Validate the v3 core unchanged.
        fields[0] = "3";
        while fields.last().is_some_and(|s| s.contains('=')) {
            let (key, id) = fields.pop()?.split_once('=')?;
            match key {
                "palette" => p.palette = Palette::from_id(id).unwrap_or_default(),
                "glass" => p.glass = GlassStyle::from_id(id).unwrap_or_default(),
                "material" => p.material = Material::from_id(id).unwrap_or_default(),
                _ => {}
            }
        }
    }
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
            p.relative = relative(rx, ry)?;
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
        "4 {x} {y} {} {} {} false {} {} {} {} {} {} {} {order} {} {} {} {} {} {} {} {} {a} {b} {keys} palette={} material={} glass={}\n",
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
        p.display,
        p.palette.id(),
        p.material.id(),
        p.glass.id()
    )
}
// V4 keeps placements in the same atomic file as the global preferences.
// V3 screen files are read once for migration and never written again.
#[derive(Clone, Copy, Debug)]
struct Placement {
    point: (f64, f64),
    relative: Option<(f64, f64)>,
    corner: u8,
}
type Positions = BTreeMap<u32, Placement>;

fn remember(positions: &mut Positions, p: Preferences) {
    if p.display != 0
        && let Some(point) = p.position
    {
        positions.insert(
            p.display,
            Placement {
                point,
                relative: p.relative,
                corner: p.corner,
            },
        );
    }
}

fn relative(rx: &str, ry: &str) -> Option<Option<(f64, f64)>> {
    if (rx, ry) == ("-", "-") {
        return Some(None);
    }
    let (x, y) = (rx.parse().ok()?, ry.parse().ok()?);
    ((0.0..=1.).contains(&x) && (0.0..=1.).contains(&y)).then_some(Some((x, y)))
}

fn decode_file(text: &str) -> Option<(Preferences, Positions)> {
    let mut lines = text.trim().lines();
    let p = decode(lines.next()?)?;
    let mut positions = Positions::new();
    for line in lines {
        let fields: Vec<_> = line.split_whitespace().collect();
        let ["screen", id, x, y, corner, a, b] = fields.as_slice() else {
            return None;
        };
        let (id, corner) = (id.parse().ok()?, corner.parse().ok()?);
        let point = (x.parse::<f64>().ok()?, y.parse::<f64>().ok()?);
        if id == 0
            || corner > 4
            || !point.0.is_finite()
            || !point.1.is_finite()
            || positions.contains_key(&id)
        {
            return None;
        }
        positions.insert(
            id,
            Placement {
                point,
                corner,
                relative: relative(a, b)?,
            },
        );
    }
    remember(&mut positions, p);
    Some((p, positions))
}

fn read_valid(base: &Path) -> Option<(Preferences, Positions, &'static str)> {
    for name in ["settings", "settings.bak"] {
        if let Ok(text) = fs::read_to_string(base.join(name))
            && let Some((p, positions)) = decode_file(&text)
        {
            let notice = if name == "settings.bak" {
                "配置已从备份恢复"
            } else if text
                .split_whitespace()
                .any(|field| match field.split_once('=') {
                    Some(("palette", id)) => Palette::from_id(id).is_none(),
                    Some(("glass", id)) => GlassStyle::from_id(id).is_none(),
                    Some(("material", id)) => Material::from_id(id).is_none(),
                    _ => false,
                })
            {
                "未知配色或材质已恢复默认"
            } else {
                ""
            };
            return Some((p, positions, notice));
        }
    }
    None
}

pub fn profile(base: &Path, id: u32, global: Preferences) -> Preferences {
    if global.display == id {
        return global;
    }
    let position = read_valid(base).and_then(|(_, positions, _)| positions.get(&id).copied());
    Preferences {
        display: id,
        position: position.map(|l| l.point),
        relative: position.and_then(|l| l.relative),
        corner: position.map_or(2, |l| l.corner),
        ..global
    }
}

pub fn load(base: &Path) -> (Preferences, &'static str) {
    if let Some((p, _, notice)) = read_valid(base) {
        return (p, notice);
    }
    let message = if base.join("settings").exists() {
        "配置无法读取，已恢复默认"
    } else {
        "点击看趋势 · 拖动移动 · 右键设置"
    };
    (Preferences::default(), message)
}

const LEGACY: &str = "before-v4";
fn legacy_id(name: &str) -> Option<u32> {
    name.strip_prefix("screen-")?.parse().ok()
}

// Complete the archive before replacing any file, including automatic repairs.
// A failed copy leaves only a staging directory, never a partial rollback set.
fn archive_legacy(base: &Path) -> io::Result<()> {
    let dest = base.join(LEGACY);
    if dest.is_dir() {
        return Ok(());
    }
    let stage = base.join(format!(
        ".migration-{}-{}",
        std::process::id(),
        glint_macos::counters::now().as_nanos()
    ));
    fs::create_dir(&stage)?;
    let result = (|| {
        for entry in fs::read_dir(base)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if matches!(name, "settings" | "settings.bak") || legacy_id(name).is_some() {
                if !entry.file_type()?.is_file() {
                    return Err(io::Error::other("unexpected profile entry"));
                }
                fs::copy(entry.path(), stage.join(name))?;
            }
        }
        fs::rename(&stage, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

fn is_v4(s: &str) -> bool {
    s.split_whitespace().next() == Some("4")
}
pub fn needs_migration(base: &Path) -> bool {
    fs::read_to_string(base.join("settings")).is_ok_and(|s| !is_v4(&s) && decode_file(&s).is_some())
}

fn optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn save(base: &Path, p: &Preferences) -> io::Result<()> {
    use std::fmt::Write;
    let file = base.join("settings");
    let backup = base.join("settings.bak");
    let primary = optional(&file)?;
    let valid = primary.as_deref().and_then(decode_file);
    let old = primary.as_ref().filter(|_| valid.is_some());
    let (mut positions, migrated) = if let Some((_, positions)) = valid {
        (positions, old.is_some_and(|s| is_v4(s)))
    } else if let Some(text) = optional(&backup)?
        && let Some((_, positions)) = decode_file(&text)
    {
        (positions, is_v4(&text))
    } else {
        (Positions::new(), false)
    };
    if !migrated {
        archive_legacy(base)?;
        for entry in fs::read_dir(base.join(LEGACY))? {
            let entry = entry?;
            if let Some(id) = entry.file_name().to_str().and_then(legacy_id)
                && let Some(screen) = optional(&entry.path())?.as_deref().and_then(decode)
                && screen.display == id
                && !positions.contains_key(&id)
            {
                remember(&mut positions, screen);
            }
        }
    }
    let mut text = encode(p);
    positions.remove(&p.display);
    for (id, place) in positions {
        let (x, y) = place.point;
        let (a, b) = place.relative.map_or(("-".into(), "-".into()), |(a, b)| {
            (a.to_string(), b.to_string())
        });
        writeln!(text, "screen {id} {x} {y} {} {a} {b}", place.corner).unwrap();
    }
    if old == Some(&text) {
        return Ok(());
    }
    fs::write(base.join(".next"), &text)?;
    if old.is_some() || !backup.exists() {
        fs::write(base.join(".backup"), old.unwrap_or(&text))?;
        fs::rename(base.join(".backup"), backup)?;
    }
    fs::rename(base.join(".next"), file)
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
    fn v4_round_trip() {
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
    fn fixture() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "glint-config-{}-{}-{}",
            std::process::id(),
            glint_macos::counters::now().as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    const V3: &str = "3 70 80 false true false false 85 255 true 1 2 0 7 0,1,2,4,5,6,7 2 3 2 true true true 0 11 0.2 0.3 6190 0 0";
    const OTHER: &str = "3 993 150 true true false false 40 7 false 0 0 2 1 1,0,2,4,5,6,7 1 1 2 true true false 4 22 1 1 0 0 0";

    #[test]
    fn archived_v3_screen_only_supplies_location() {
        let dir = fixture();
        for (name, data) in [
            ("settings", V3),
            ("settings.bak", OTHER),
            ("screen-22", OTHER),
            ("screen-11", V3),
        ] {
            fs::write(dir.join(name), data).unwrap();
        }
        let (mut p, notice) = load(&dir);
        assert_eq!(notice, "");
        assert!(needs_migration(&dir));
        assert_eq!(
            (p.palette, p.material, p.theme, p.opacity),
            (Palette::Glint, Material::Classic, 2, 85)
        );
        save(&dir, &p).unwrap();
        assert!(!needs_migration(&dir));
        let initial = fs::read(dir.join("settings")).unwrap();
        save(&dir, &p).unwrap();
        assert_eq!(fs::read(dir.join("settings")).unwrap(), initial);
        p.palette = Palette::Ocean;
        p.material = Material::Minimal;
        let target = profile(&dir, 22, p);
        assert_eq!(
            target,
            Preferences {
                display: 22,
                position: Some((993., 150.)),
                relative: Some((1., 1.)),
                corner: 4,
                ..p
            }
        );
        save(&dir, &target).unwrap();
        assert_eq!(profile(&dir, 11, load(&dir).0), p);
        assert_eq!(
            profile(&dir, 33, p),
            Preferences {
                display: 33,
                position: None,
                relative: None,
                corner: 2,
                ..p
            }
        );
        for (name, data) in [
            ("settings", V3),
            ("settings.bak", OTHER),
            ("screen-22", OTHER),
            ("screen-11", V3),
        ] {
            assert_eq!(
                fs::read_to_string(dir.join(LEGACY).join(name)).unwrap(),
                data
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn interrupted_save_does_not_publish_a_partial_profile() {
        let dir = fixture();
        fs::write(dir.join("settings"), "bad data").unwrap();
        fs::write(dir.join("settings.bak"), V3).unwrap();
        let (old, notice) = load(&dir);
        assert!(!notice.is_empty());
        fs::create_dir(dir.join(".next")).unwrap();
        assert!(save(&dir, &old).is_err());
        assert_eq!(load(&dir).0, old);
        fs::remove_dir(dir.join(".next")).unwrap();
        save(&dir, &old).unwrap();
        fs::create_dir(dir.join(".backup")).unwrap();
        let new = Preferences {
            palette: Palette::Iris,
            material: Material::Minimal,
            ..old
        };
        assert!(save(&dir, &new).is_err());
        assert_eq!(load(&dir).0, old);
        fs::remove_dir(dir.join(".backup")).unwrap();
        save(&dir, &new).unwrap();
        assert_eq!(load(&dir).0, new);
        assert_eq!(
            fs::read_to_string(dir.join(LEGACY).join("settings")).unwrap(),
            "bad data"
        );
        assert_eq!(
            fs::read_to_string(dir.join(LEGACY).join("settings.bak")).unwrap(),
            V3
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unknown_appearance_is_reported_without_losing_other_fields() {
        let dir = fixture();
        let old = decode(V3).unwrap();
        let text = encode(&old)
            .replace("palette=glint", "palette=lunar")
            .replace("material=classic", "material=minimal");
        fs::write(dir.join("settings"), text).unwrap();
        let (restored, notice) = load(&dir);
        assert_eq!(
            restored,
            Preferences {
                material: Material::Minimal,
                ..old
            }
        );
        assert!(notice.contains("未知"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn named_fields_are_independent_and_backwards_compatible() {
        let original = decode(V3).unwrap();
        let core = V3.replacen("3 ", "4 ", 1);
        assert_eq!(decode(&core), Some(original));
        for palette in Palette::ALL {
            for material in [
                Material::Classic,
                Material::Minimal,
                Material::Frosted,
                Material::Glass,
            ] {
                let p = Preferences {
                    glass: GlassStyle::Clear,
                    palette,
                    material,
                    ..original
                };
                assert_eq!(decode(&encode(&p)), Some(p));
            }
        }
        for (extra, palette, material) in [
            (
                "palette=iris material=unsupported",
                Palette::Iris,
                Material::Classic,
            ),
            (
                "palette=unknown material=minimal",
                Palette::Glint,
                Material::Minimal,
            ),
            ("material=minimal", Palette::Glint, Material::Minimal),
            (
                "material=classic palette=sand",
                Palette::Sand,
                Material::Classic,
            ),
        ] {
            assert_eq!(
                decode(&format!("{core} {extra}")),
                Some(Preferences {
                    palette,
                    material,
                    ..original
                })
            );
        }
        for record in [
            "screen 5 0 NaN 0 - -",
            "screen 8 0 0 5 - -",
            "screen 2 0 0 0 2 0",
            "screen 8 0",
        ] {
            assert!(decode_file(&format!("{core}\n{record}")).is_none());
        }
    }
}
