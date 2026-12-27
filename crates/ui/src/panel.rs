use crate::{Command, Mode};
use rune::{Color, Cx, El, TextStyle, col, el, row, text};
use std::sync::mpsc::Sender;

pub const SIZE: (f32, f32) = (260., 50.);
const MINT: Color = Color {
    r: 0.40,
    g: 0.94,
    b: 0.78,
    a: 1.,
};
const BG: Color = Color {
    r: 0.055,
    g: 0.085,
    b: 0.12,
    a: 0.96,
};

pub struct Panel {
    pub mode: Mode,
    pub tick: u32,
    pub commands: Sender<Command>,
}

fn label(value: impl Into<String>, size: f32, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(size, 600.))
        .color(color)
}

fn grip() -> El {
    let dot = || el().size(3., 3.).radius(1.5).fill(MINT);
    let dots = || col().gap(3.).child(dot()).child(dot()).child(dot());
    row()
        .key("grip")
        .label("Drag panel")
        .size(30., 42.)
        .center()
        .hit()
        .window_drag()
        .cursor(rune::Cursor::Grab)
        .gap(3.)
        .child(dots())
        .child(dots())
}

pub fn view(s: &Panel, _: &mut Cx<Panel>) -> El {
    let editing = s.mode == Mode::Edit;
    let mut signal = row().size(78., 22.).center().gap(2.);
    for i in 0..13 {
        let value = (i + s.tick) % 13;
        let height = [5., 8., 6., 11., 16., 12., 8., 9., 6., 11., 19., 12., 7.][value as usize];
        signal = signal.child(
            el().size(4., height)
                .radius(2.)
                .fill(MINT.alpha(0.42 + height / 34.)),
        );
    }
    let action = if editing {
        el().key("lock")
            .label("Lock panel")
            .hit()
            .size(44., 28.)
            .center()
            .radius(8.)
            .fill(MINT)
            .child(label("Lock", 12., BG))
            .on_press(|s: &mut Panel| {
                let _ = s.commands.send(Command::Set(Mode::Locked));
            })
    } else {
        label(
            if s.mode == Mode::Demo {
                "1 Hz"
            } else {
                "Locked"
            },
            11.,
            MINT,
        )
    };
    row()
        .size(SIZE.0, SIZE.1)
        .radius(14.)
        .center()
        .gap(6.)
        .fill(BG)
        .child(if editing {
            grip()
        } else {
            el().size(30., 42.)
                .center()
                .child(el().size(7., 7.).radius(4.).fill(MINT))
        })
        .child(
            col()
                .size(77., 42.)
                .center()
                .child(label("M0   DEMO", 10., Color::WHITE.alpha(0.67)))
                .child(label(
                    format!("CPU  {}%", 23 + s.tick % 41),
                    14.,
                    Color::WHITE,
                )),
        )
        .child(signal)
        .child(el().size(50., 40.).center().child(action))
}
