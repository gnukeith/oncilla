use super::*;
use std::{f32::consts::TAU, time::Duration};

const SPELLS: [&str; 4] = [
    "Mixing mana…",
    "Weaving hand signs…",
    "Channeling ki…",
    "Transmuting ideas…",
];

pub(super) fn spell(chat: i64, motion: bool) -> AnyElement {
    // GPUI moves the three sprites in the existing scene between caption changes.
    let layer = |data: &[u8], color, animation: TimedTransformation| {
        svg()
            .data(data)
            .absolute()
            .size(px(34.))
            .text_color(rgb(color))
            .when(motion, |s| {
                s.with_timed_transformation(animation.with_max_fps(30.))
            })
    };
    let circle = div()
        .relative()
        .size(px(34.))
        .flex_shrink_0()
        .child(layer(
            include_bytes!("orbit.svg"),
            0xbcb3ff,
            TimedTransformation::rotation(Duration::from_secs(6), Transformation::default()),
        ))
        .child(layer(
            include_bytes!("runes.svg"),
            palette().accent,
            TimedTransformation::new(Duration::from_secs(4))
                .to(Transformation::rotate(radians(-TAU))),
        ))
        .child(layer(
            include_bytes!("spark.svg"),
            0xe2fff4,
            TimedTransformation::new(Duration::from_millis(1800))
                .to(Transformation::scale(size(0.65, 0.65)).with_alpha(0.65))
                .with_easing(Easing::EaseInOut)
                .alternate(),
        ));
    let indicator = row()
        .debug_selector(|| "thinking".into())
        .gap_2()
        .text_size(px(14.))
        .text_color(rgb(palette().accent))
        .child(circle);
    if !motion {
        return indicator.child("Thinking…").into_any_element();
    }
    indicator
        .with_animation(
            ("spell", chat as usize),
            Animation::new(Duration::from_secs(3 * SPELLS.len() as u64))
                .repeat()
                .with_steps(SPELLS.len()),
            |row, phase| row.child(SPELLS[(phase * SPELLS.len() as f32) as usize]),
        )
        .into_any_element()
}
