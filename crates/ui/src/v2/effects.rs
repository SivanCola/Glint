//! Stored preferences are never overwritten with platform fallbacks.
use super::{GlassStyle, Material, Preferences};
use std::collections::BTreeMap;

const BLUR: u8 = 1;
const GLASS: u8 = 2;
const REDUCE: u8 = 4;
const CONTRAST: u8 = 8;

/// Native values 2–4 match material.m. Opaque is a temporary accessibility override.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum Effect {
    #[default]
    Classic = 0,
    Minimal = 1,
    Frosted = 2,
    Regular = 3,
    Clear = 4,
    Opaque = 5,
}
impl Effect {
    pub fn native(self) -> bool {
        matches!(self, Self::Regular | Self::Clear | Self::Frosted)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "经典",
            Self::Minimal => "极简透明",
            Self::Frosted => "磨砂玻璃",
            Self::Regular => "液态玻璃 · 常规",
            Self::Clear => "液态玻璃 · 通透",
            Self::Opaque => "不透明经典",
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Effects {
    capabilities: u8,
    failures: BTreeMap<u32, u8>,
}
impl Effects {
    pub fn current() -> Self {
        let mut capabilities = super::events::capabilities();
        match std::env::var("RUNE_SYSTEM_MATERIAL")
            .unwrap_or_default()
            .trim()
        {
            "legacy" => capabilities &= !GLASS,
            "off" | "0" => capabilities &= !(BLUR | GLASS),
            _ => {}
        }
        Self {
            capabilities,
            ..Self::default()
        }
    }
    pub fn forget_copies(&mut self) -> bool {
        let len = self.failures.len();
        self.failures.retain(|region, _| *region < 3);
        self.failures.len() != len
    }
    pub fn fail(&mut self, region: u32, effect: u8) -> bool {
        if !(2..=4).contains(&effect) {
            return false;
        }
        let entry = self.failures.entry(region).or_default();
        let previous = *entry;
        *entry |= 1 << effect;
        previous != *entry
    }
    pub fn resolve(&self, region: u32, p: &Preferences) -> Effect {
        let caps = self.capabilities;
        if caps & REDUCE != 0 {
            return Effect::Opaque;
        }
        let failed = self.failures.get(&region).copied().unwrap_or(0);
        let available = |e: Effect| failed & (1 << e as u8) == 0;
        match p.material {
            Material::Classic => return Effect::Classic,
            Material::Minimal => return Effect::Minimal,
            Material::Glass if caps & GLASS != 0 => {
                if p.glass == GlassStyle::Clear && caps & CONTRAST == 0 && available(Effect::Clear)
                {
                    return Effect::Clear;
                }
                if available(Effect::Regular) {
                    return Effect::Regular;
                }
            }
            _ => {}
        }
        if caps & BLUR != 0 && available(Effect::Frosted) {
            Effect::Frosted
        } else {
            Effect::Classic
        }
    }
    pub fn notice(&self, p: &Preferences) -> Option<String> {
        let actual = self.resolve(0, p);
        if actual == Effect::Opaque {
            return Some("系统已开启减少透明度 · 当前使用不透明经典背景".into());
        }
        if let Some((&id, _)) = self.failures.first_key_value() {
            let location = match id {
                0 => "悬浮窗",
                1 => "详情工具栏",
                2 => "设置导航栏",
                _ => "副本",
            };
            return Some(format!(
                "{location}材质加载失败 · 当前使用{}，保留原选择",
                self.resolve(id, p).name()
            ));
        }
        let reason = match (p.material, actual) {
            (Material::Glass, Effect::Regular) if p.glass == GlassStyle::Clear => {
                "增强对比度已开启"
            }
            (Material::Glass, Effect::Frosted | Effect::Classic) => "系统未提供液态玻璃",
            (Material::Frosted, Effect::Classic) => "系统未提供磨砂玻璃",
            _ => return None,
        };
        Some(format!("{reason} · 当前使用{}，保留原选择", actual.name()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn requested() -> Preferences {
        Preferences {
            material: Material::Glass,
            glass: GlassStyle::Clear,
            opacity: 65,
            ..Default::default()
        }
    }
    fn policy(capabilities: u8) -> Effects {
        Effects {
            capabilities,
            ..Default::default()
        }
    }

    #[test]
    fn capability_fallback_and_restore_do_not_rewrite_selection() {
        let mut p = requested();
        for (caps, expect) in [
            (3, Effect::Clear),
            (1, Effect::Frosted),
            (0, Effect::Classic),
            (7, Effect::Opaque),
            (11, Effect::Regular),
            (3, Effect::Clear),
        ] {
            let state = policy(caps);
            assert_eq!(state.resolve(0, &p), expect);
            assert_eq!(state.notice(&p).is_some(), expect != Effect::Clear);
        }
        assert_eq!(p, requested());
        p.material = Material::Classic;
        assert_eq!(policy(3).resolve(0, &p), Effect::Classic);
    }
    #[test]
    fn mount_failures_step_down_locally_and_expire_with_the_copy() {
        let mut state = policy(3);
        let p = requested();
        for (failed, expected) in [
            (4, Effect::Regular),
            (3, Effect::Frosted),
            (2, Effect::Classic),
        ] {
            assert!(state.fail(3, failed));
            assert!(!state.fail(3, failed));
            assert_eq!(state.resolve(3, &p), expected);
            assert!(state.notice(&p).unwrap().contains("副本"));
            for other in [0, 1, 2, 4] {
                assert_eq!(state.resolve(other, &p), Effect::Clear);
            }
        }
        state.fail(1, 4);
        assert!(state.forget_copies());
        assert_eq!(state.resolve(1, &p), Effect::Regular);
        assert_eq!(state.resolve(3, &p), Effect::Clear);
    }
    #[test]
    fn accessibility_wins_even_for_transparent_text() {
        for material in [
            Material::Frosted,
            Material::Minimal,
            Material::Classic,
            Material::Glass,
        ] {
            let p = Preferences {
                material,
                ..requested()
            };
            for caps in 0..16 {
                let actual = policy(caps).resolve(0, &p);
                if caps & REDUCE != 0 {
                    assert_eq!(actual, Effect::Opaque);
                }
                if actual == Effect::Frosted {
                    assert!(caps & BLUR != 0);
                }
                if matches!(actual, Effect::Regular | Effect::Clear) {
                    assert!(caps & GLASS != 0);
                    assert_eq!(material, Material::Glass);
                }
            }
        }
    }
}
