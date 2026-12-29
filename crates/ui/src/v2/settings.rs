use super::*;
use glint_macos::displays::Screen;
use glint_metrics::ALL;

#[path = "items.rs"]
mod items;

#[derive(Clone, Default)]
pub(in crate::v2) struct Draft {
    pub tab: usize,
    pub note: String,
    pub recording: Option<usize>,
    pub screens: Vec<Screen>,
    pub interfaces: Vec<u32>,
    pub login_status: i32,
    pub sorting: Option<items::Sorting>,
}
fn key_name(code: u32) -> String {
    if code == 0 {
        return "录入快捷键".into();
    }
    let mut text = String::new();
    for (flag, symbol) in [(4096, "⌃"), (2048, "⌥"), (512, "⇧"), (256, "⌘")] {
        if code & flag != 0 {
            text.push_str(symbol);
        }
    }
    let key = (code & 255) as usize;
    let keys = "ASDFHGZXCV·BQWERYT123465=97-80]OU[IP↩LJ'K;＼,/NM.⇥␣";
    if let Some(c) = keys.chars().nth(key) {
        text.push(c);
    } else {
        text.push_str(&format!("键 {key}"));
    }
    text
}
pub(in crate::v2) fn recorded(s: &mut Model, i: usize, key: u32) {
    if i >= 3 || s.draft.recording != Some(i) {
        return;
    }
    s.draft.recording = None;
    s.draft.note = if key == 0 {
        String::new()
    } else if key & 0x1900 == 0 {
        "请同时按住 ⌘、⌥ 或 ⌃ 中至少一个修饰键".into()
    } else if s
        .prefs
        .keys
        .iter()
        .enumerate()
        .any(|(j, &k)| j != i && k == key)
    {
        "该按键已分配给其他操作，请重新录入".into()
    } else {
        s.prefs.keys[i] = key;
        "点完成后检查系统快捷键冲突".into()
    };
}
fn action(node: El, label: impl Into<String>, f: impl Fn(&mut Model) + 'static) -> El {
    node.hit()
        .role("button")
        .focusable(true)
        .label(label.into())
        .cursor(rune::Cursor::Pointer)
        .on_press(move |s: &mut Model, tx: &mut rune::Tx| {
            tx.instant();
            if s.draft.recording.take().is_some() {
                events::record(-1);
            }
            s.draft.note.clear();
            let before = s.prefs;
            f(s);
            if before != s.prefs {
                let _ = s.tx.send(Event::Preview(s.prefs));
            }
        })
}
fn button(x: f32, y: f32, w: f32, label: &str, on: bool, f: impl Fn(&mut Model) + 'static) -> El {
    action(
        rect(x, y, w, 32., if on { accent() } else { ink().alpha(0.065) })
            .radius(8.)
            .center()
            .child(txt(label, 13., if on { bg() } else { ink() })),
        label,
        f,
    )
}
fn row(root: El, y: f32, name: &str) -> El {
    root.child(left(24., y + 6., name, 13.5, ink()))
}
fn choices(
    mut root: El,
    y: f32,
    name: &str,
    options: &[&str],
    chosen: u8,
    set: fn(&mut Preferences, u8),
) -> El {
    let step = 310. / options.len() as f32;
    root = row(root, y, name).child(rect(165., y - 1., 311., 34., ink().alpha(0.054)).radius(9.));
    for (i, &option) in options.iter().enumerate() {
        let on = i == chosen as usize;
        let cell = rect(
            167. + i as f32 * step,
            y + 1.,
            step - 3.,
            30.,
            if on { selected() } else { ink().alpha(0.) },
        )
        .radius(7.)
        .center()
        .child(txt(option, 12.5, if on { accent() } else { muted() }));
        root = root.child(action(cell, format!("{name} {option}"), move |s| {
            set(&mut s.prefs, i as u8)
        }));
    }
    root
}
fn toggle(x: f32, y: f32, on: bool, label: &str, f: impl Fn(&mut Model) + 'static) -> El {
    action(
        el().absolute(x, y).size(46., 32.).center().child(
            el().size(36., 21.)
                .radius(10.5)
                .fill(if on { accent() } else { ink().alpha(0.21) })
                .child(
                    rect(
                        if on { 17. } else { 2. },
                        2.,
                        17.,
                        17.,
                        if on { bg() } else { ink() },
                    )
                    .radius(8.5),
                ),
        ),
        format!("{label} {}", if on { "已开" } else { "已关" }),
        f,
    )
}
fn switch(
    root: El,
    y: f32,
    title: &str,
    help: &str,
    on: bool,
    f: impl Fn(&mut Model) + 'static,
) -> El {
    root.child(left(24., y, title, 13.5, ink()))
        .child(left(24., y + 21., help, 11.5, muted()))
        .child(toggle(432., y + 1., on, title, f))
}
fn appearance(mut root: El, p: Preferences) -> El {
    let light = colors().light;
    for (index, palette) in Palette::ALL.into_iter().enumerate() {
        let name = match palette {
            Palette::Glint => "灵犀",
            Palette::Graphite => "石墨",
            Palette::Ocean => "深海",
            Palette::Sand => "暖砂",
            Palette::Iris => "鸢尾",
            Palette::Contrast => "高对比",
        };
        let selected = p.palette == palette;
        let swatch = Colors::resolve(palette, light);
        let tile = rect(24. + index as f32 * 76., 113., 71., 57., swatch.bg)
            .radius(10.)
            .border(
                if selected { 2. } else { 1. },
                if selected {
                    accent()
                } else {
                    ink().alpha(0.18)
                },
            )
            .child(rect(16., 14., 17., 6., swatch.accent).radius(3.))
            .child(rect(36., 14., 10., 6., swatch.secondary).radius(3.))
            .child(rect(49., 14., 6., 6., swatch.fg).radius(3.))
            .child(center(0., 25., 71., 25., name, 12., swatch.fg));
        let tile = if selected {
            tile.child(rect(56., 2., 13., 13., accent()).radius(7.).child(center(
                0.,
                0.,
                13.,
                13.,
                "✓",
                9.,
                bg(),
            )))
        } else {
            tile
        };
        root = root.child(action(
            tile,
            format!("配色 {name}{}", if selected { "，已选" } else { "" }),
            move |s| s.prefs.palette = palette,
        ));
    }
    root = choices(
        root,
        184.,
        "布局",
        &["双行", "横排", "竖排"],
        p.layout,
        |p, i| p.layout = i,
    );
    root = choices(
        root,
        226.,
        "窗口大小",
        &["标准", "Mini"],
        p.mini as u8,
        |p, i| p.mini = i == 1,
    );
    root = choices(
        root,
        268.,
        "明暗模式",
        &["深色", "浅色", "跟随系统"],
        p.theme,
        |p, i| p.theme = i,
    );
    root = choices(
        root,
        310.,
        "字号",
        &["小", "标准", "大"],
        p.font,
        |p, i| p.font = i,
    );
    let selected = match p.material {
        Material::Classic => 0,
        Material::Frosted => 1,
        Material::Glass => 2,
        Material::Minimal => 3,
    };
    root = choices(
        root,
        352.,
        "背景材质",
        &["经典", "磨砂玻璃", "液态玻璃", "极简透明"],
        selected,
        |p, i| {
            p.material = [
                Material::Classic,
                Material::Frosted,
                Material::Glass,
                Material::Minimal,
            ][i as usize];
        },
    );
    root = match p.material {
        Material::Glass => choices(
            root,
            394.,
            "玻璃样式",
            &["常规", "通透"],
            (p.glass == GlassStyle::Clear) as u8,
            |p, i| {
                p.glass = if i == 1 {
                    GlassStyle::Clear
                } else {
                    GlassStyle::Regular
                };
            },
        ),
        Material::Minimal | Material::Frosted => {
            let label = if p.material == Material::Minimal {
                "仅显示读数"
            } else {
                "系统磨砂"
            };
            root.child(left(24., 400., "背景不透明度", 13.5, muted()))
                .child(right(
                    155.,
                    401.,
                    320.,
                    format!("{label} · 经典背景保留 {}%", p.opacity),
                    12.,
                    muted(),
                ))
        }
        Material::Classic => row(root, 394., "背景不透明度")
            .child(button(323., 394., 38., "−", false, |s| {
                s.prefs.opacity = ((s.prefs.opacity - 1) / 5 * 5).max(35)
            }))
            .child(center(
                362.,
                394.,
                75.,
                32.,
                format!("{}%", p.opacity),
                13.,
                ink(),
            ))
            .child(button(437., 394., 38., "+", false, |s| {
                s.prefs.opacity = ((s.prefs.opacity / 5 + 1) * 5).min(100)
            })),
    };
    root = choices(
        root,
        436.,
        "本屏位置",
        &["自由", "左上", "右上", "左下", "右下"],
        p.corner,
        |p, i| p.corner = i,
    );
    root
}
fn sampling(mut root: El, s: &Model) -> El {
    let p = s.prefs;
    root = choices(
        root,
        151.,
        "基础采样间隔",
        &["1 秒", "2 秒", "5 秒"],
        match p.interval {
            1 => 0,
            2 => 1,
            _ => 2,
        },
        |p, i| p.interval = [1, 2, 5][i as usize],
    );
    let name = if p.interface == 0 {
        "全部物理接口".into()
    } else {
        format!(
            "en{}{}",
            p.interface - 1,
            if s.draft.interfaces.contains(&p.interface) {
                ""
            } else {
                " · 已断开"
            }
        )
    };
    root = row(root, 201., "网络接口").child(button(
        166.,
        201.,
        309.,
        &format!("{name}   ›"),
        false,
        |s| {
            let interfaces = &s.draft.interfaces;
            s.prefs.interface = interfaces
                .iter()
                .copied()
                .find(|n| *n > s.prefs.interface)
                .unwrap_or(0);
            if interfaces.is_empty() {
                s.draft.note = "未找到已连接的物理网卡".into();
            }
        },
    ));
    for (i, m) in ALL.into_iter().enumerate() {
        let y = 266. + (i / 2) as f32 * 48.;
        let x = 24. + (i % 2) as f32 * 233.;
        root = root
            .child(left(x, y + 6., m.name(), 13., ink()))
            .child(toggle(
                x + 173.,
                y,
                m.enabled(p.metrics),
                m.name(),
                move |s| s.prefs.metrics ^= m.bit(),
            ));
    }
    root.child(left(
        24.,
        462.,
        "未常驻的硬件指标仅在展开详情时读取。",
        12.,
        muted(),
    ))
}
fn desktop(mut root: El, s: &Model) -> El {
    let p = s.prefs;
    let screens = &s.draft.screens;
    let idx = screens.iter().position(|v| v.id == p.display).unwrap_or(0);
    if let Some(v) = screens.get(idx) {
        let name = format!(
            "{}   {:.0} × {:.0} pt    {}×    ›",
            if idx == 0 {
                "主屏".into()
            } else {
                format!("屏幕 {}", idx + 1)
            },
            v.w,
            v.h,
            v.scale
        );
        root = row(root, 146., "交互屏幕").child(button(166., 146., 309., &name, false, |s| {
            let screens = &s.draft.screens;
            if screens.len() < 2 {
                s.draft.note = "当前只有一块屏幕，连接后可在此切换".into();
                return;
            }
            let i = screens
                .iter()
                .position(|v| v.id == s.prefs.display)
                .unwrap_or(0);
            let _ =
                s.tx.send(Event::Screen(screens[(i + 1) % screens.len()].id));
        }));
    }
    root = choices(
        root,
        193.,
        "窗口层级",
        &["桌面", "普通", "置顶"],
        p.level,
        |p, i| p.level = i,
    );
    root = switch(
        root,
        247.,
        "其他屏幕同步显示",
        "在其他显示器右上角显示只读、穿透的副本",
        p.mirror,
        |s| s.prefs.mirror = !s.prefs.mirror,
    );
    root = switch(
        root,
        304.,
        "所有桌面空间",
        "关闭后只在当前空间保留窗口",
        p.spaces,
        |s| {
            s.prefs.spaces = !s.prefs.spaces;
            if !s.prefs.spaces {
                s.prefs.full = false;
            }
        },
    );
    root = switch(
        root,
        361.,
        "在全屏应用上方显示",
        "允许小窗加入全屏空间，受系统窗口策略限制",
        p.full,
        |s| {
            s.prefs.full = !s.prefs.full;
            if s.prefs.full {
                s.prefs.spaces = true;
            }
        },
    );
    switch(
        root,
        418.,
        "贴近边缘时吸附",
        "距工作区边缘 12 pt 自动贴边",
        p.snap,
        |s| s.prefs.snap = !s.prefs.snap,
    )
}
fn behavior(mut root: El, s: &Model) -> El {
    let p = s.prefs;
    root = switch(
        root,
        146.,
        "固定位置",
        "禁止拖动，保留单击查看详情",
        p.fixed,
        |s| s.prefs.fixed = !s.prefs.fixed,
    );
    root = switch(
        root,
        201.,
        "鼠标穿透",
        "完成后生效。重新打开应用可解除",
        p.pass,
        |s| s.prefs.pass = !s.prefs.pass,
    );
    let help = match s.draft.login_status {
        2 => "请在系统设置的登录项中允许此应用",
        -1 | 3 => "需要从已签名的应用包启动",
        _ => "登录 macOS 时自动打开，完成后向系统申请",
    };
    root = switch(root, 256., "登录时启动", help, p.login, |s| {
        s.prefs.login = !s.prefs.login
    });
    for (i, name) in ["找回并解除穿透", "显示或隐藏", "切换鼠标穿透"]
        .into_iter()
        .enumerate()
    {
        let y = 318. + i as f32 * 47.;
        let label = if s.draft.recording == Some(i) {
            "按下组合键…".into()
        } else {
            key_name(p.keys[i])
        };
        root = row(root, y, name)
            .child(button(
                211.,
                y,
                193.,
                &label,
                s.draft.recording == Some(i),
                move |s| {
                    s.draft.recording = Some(i);
                    events::record(i as i32);
                },
            ))
            .child(button(412., y, 63., "清除", false, move |s| {
                s.prefs.keys[i] = 0
            }));
    }
    root
}
pub(super) fn settings(s: &Model) -> El {
    let mut root = panel_surface(PREFS, 53., 104.)
        .child(left(23., 18., "灵犀 · Glint 设置", 18., ink()))
        .child(button(443., 14., 33., "×", false, |s| {
            let _ = s.tx.send(Event::Cancel);
        }))
        .child(rect(21., 60., 458., 37., ink().alpha(0.05)).radius(10.));
    for (i, name) in ["外观", "常驻指标", "采集", "桌面", "交互"]
        .into_iter()
        .enumerate()
    {
        let x = 24. + i as f32 * 91.;
        root = root.child(button(x, 62., 88., name, i == s.draft.tab, move |s| {
            s.draft.tab = i
        }));
    }
    let help = [
        "",
        if s.prefs.shown.count_ones() == 1 {
            "再启用一项即可拖动排序。"
        } else {
            "拖动已启用的指标排序，或选中后用上下方向键调整。"
        },
        "基础间隔控制 CPU、内存和网络。关闭采集会清空该项历史。",
        "所有屏幕共用外观，各自记住小窗位置。",
        "点击录入全局快捷键，Esc 取消录入。",
    ][s.draft.tab];
    if s.draft.tab != 0 {
        root = root.child(left(24., 110., help, 12., muted()));
    }
    root = match s.draft.tab {
        0 => appearance(root, s.prefs),
        1 => items::list(root, s),
        2 => sampling(root, s),
        3 => desktop(root, s),
        _ => behavior(root, s),
    };
    if s.draft.note.is_empty() && s.draft.tab == 0 {
        let (w, h) = layout::size(&s.prefs);
        root = root.child(left(
            24.,
            478.,
            s.effects.notice(&s.prefs).unwrap_or_else(|| {
                format!("{w:.0} × {h:.0} pt    ·    外观同步到所有屏幕，位置单独保存")
            }),
            11.5,
            muted(),
        ));
    }
    if !s.draft.note.is_empty() {
        root = root.child(left(24., 484., &s.draft.note, 11.5, warning()));
    }
    root.child(rect(24., 506., 452., 1., ink().alpha(0.13)))
        .child(button(24., 522., 86., "恢复默认", false, |s| {
            s.prefs = Preferences {
                display: s.prefs.display,
                corner: 2,
                ..Default::default()
            }
        }))
        .child(button(118., 522., 63., "退出", false, |s| {
            let _ = s.tx.send(Event::Quit);
        }))
        .child(button(316., 522., 76., "取消", false, |s| {
            let _ = s.tx.send(Event::Cancel);
        }))
        .child(button(400., 522., 76., "完成", true, |s| {
            let _ = s.tx.send(Event::Save(s.prefs));
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carbon_labels() {
        assert_eq!(key_name(0x182e), "⌃⌥M");
        assert_eq!(key_name(0x1804), "⌃⌥H");
        assert_eq!(key_name(0x1823), "⌃⌥P");
    }
}
