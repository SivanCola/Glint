use rune::OverlayInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Edit,
    Locked,
    Hidden,
    Demo,
}

impl Mode {
    pub fn input(self) -> OverlayInput {
        match self {
            Self::Edit => OverlayInput::Regions,
            Self::Locked | Self::Demo | Self::Hidden => OverlayInput::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_edit_intercepts_input() {
        for mode in [Mode::Locked, Mode::Demo, Mode::Hidden] {
            assert!(matches!(mode.input(), OverlayInput::None));
        }
        assert!(matches!(Mode::Edit.input(), OverlayInput::Regions));
    }
}
