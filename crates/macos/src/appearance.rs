//! Stable identifiers for saved preferences. Display names belong to the UI.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Palette {
    #[default]
    Glint,
    Graphite,
    Ocean,
    Sand,
    Iris,
    Contrast,
}

impl Palette {
    pub const ALL: [Self; 6] = [
        Self::Glint,
        Self::Graphite,
        Self::Ocean,
        Self::Sand,
        Self::Iris,
        Self::Contrast,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Glint => "glint",
            Self::Graphite => "graphite",
            Self::Ocean => "ocean",
            Self::Sand => "sand",
            Self::Iris => "iris",
            Self::Contrast => "contrast",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Material {
    #[default]
    Classic,
    Minimal,
    Frosted,
    Glass,
}
impl Material {
    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Minimal => "minimal",
            Self::Frosted => "frosted",
            Self::Glass => "glass",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "classic" => Some(Self::Classic),
            "minimal" => Some(Self::Minimal),
            "frosted" => Some(Self::Frosted),
            "glass" => Some(Self::Glass),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GlassStyle {
    #[default]
    Regular,
    Clear,
}
impl GlassStyle {
    pub fn id(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Clear => "clear",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "regular" => Some(Self::Regular),
            "clear" => Some(Self::Clear),
            _ => None,
        }
    }
}
