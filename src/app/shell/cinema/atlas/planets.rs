//! Small vector landscapes for the constellation. Reuse a finite palette so
//! navigating a long universe doesn't create one texture per title.
use super::*;
use iced::widget::svg::{self, Handle};
use std::{fmt::Write, sync::LazyLock};

const INKS: [(&str, &str, &str); 6] = [
    ("#230f19", "#e64928", "#ffd695"),
    ("#071836", "#277bcd", "#b4feff"),
    ("#20143f", "#7153a9", "#ffd0b1"),
    ("#031d2c", "#0e998f", "#caffde"),
    ("#311325", "#c77926", "#ffe395"),
    ("#230a22", "#cb3040", "#ffc770"),
];

fn scene(index: usize) -> Handle {
    let (sky, mid, light) = INKS[index / 6];
    let v = index % 6;
    let mut seed = (index as u32 + 15) * 41;
    let mut random = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) % n
    };
    let cx = 22 + random(43);
    let cy = 24 + random(17);
    let rad = [36, 26, 30, 22, 34, 27][v];
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
    <defs>
        <clipPath id="disc"><circle cx="50" cy="50" r="50"/></clipPath>
        <linearGradient id="h" x2="0%" y2="100%"><stop stop-color="{sky}"/><stop offset=".71" stop-color="{mid}"/><stop offset="1" stop-color="{light}"/></linearGradient>
        <radialGradient id="p" cx="30%" cy="95%" r="85%"><stop stop-color="{light}"/><stop offset=".58" stop-color="{mid}"/><stop offset="1" stop-color="{sky}"/></radialGradient>
    </defs><g clip-path="url(#disc)"><rect width="100" height="100" fill="url(#h)"/>"#
    );
    for _ in 0..32 {
        let _ = write!(
            svg,
            "<circle cx='{}' cy='{}' r='.{}' fill='{light}'/>",
            random(100),
            random(75),
            random(6) + 2
        );
    }
    let _ = write!(
        svg,
        "<circle cx='{cx}' cy='{cy}' r='{rad}' fill='url(#p)' stroke='{light}' stroke-width='.65'/>"
    );
    if v.is_multiple_of(2) {
        let _ = write!(
            svg,
            "<ellipse cx='{cx}' cy='{cy}' rx='{}' ry='{}' transform='rotate({} {cx} {cy})' fill='none' stroke='{light}' stroke-width='1'/>",
            rad + 17,
            rad / 3,
            -25 + v as i32 * 12
        );
    } else {
        let _ = write!(
            svg,
            "<circle cx='{}' cy='16' r='9' fill='{light}'/>",
            if cx > 42 { 22 } else { 73 }
        );
    }
    for (layer, alpha) in [".42", ".75", "1"].iter().enumerate() {
        svg.push_str("<path d='M0 101");
        for x in (0_i32..=100).step_by(5) {
            let y = 68 + layer as i32 * 11 + random(16) as i32
                - (x - 50).abs() * random(54) as i32 / 100;
            let _ = write!(svg, "L{x} {y}");
        }
        let _ = write!(svg, "L100 101Z' opacity='{alpha}' fill='{sky}'/>");
    }
    let _ = write!(
        svg,
        "<path d='M39 100 54 94 49 89 57 83 52 89 63 95 55 100M7 25 40 1 10 25M69 50 99 21 71 50' fill='{light}' opacity='.74'/></g></svg>"
    );
    Handle::from_memory(svg.into_bytes())
}

pub(super) fn world(color: usize, id: Uuid, size: f32) -> iced::widget::Svg<'static> {
    static ART: LazyLock<Vec<Handle>> = LazyLock::new(|| (0..36).map(scene).collect());
    let k = 6 * (color % 6) + (id.as_u128() % 6) as usize;
    svg::Svg::new(ART[k].clone()).width(size).height(size)
}
