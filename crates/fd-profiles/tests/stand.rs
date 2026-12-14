//! Stand and semi-stand development (design 0002 §9): with the published time chosen for
//! the agitation, mid-grey prints as with normal development, highlights are held back,
//! and an underexposed film keeps more of its shadows. Measured on a
//! grey scale, zones 0–X with mid-grey at zone V.

use fd_core::{Plane, SceneImage};
use fd_profiles::mono::{AgitationSpec, Style, builtin_styles, render};

const PATCH: usize = 48;

/// Print reflectance of each zone, averaged over the patch centre.
fn print_values(style: &Style) -> Vec<f64> {
    let zones: Vec<f32> = (0..=10).map(|z| 0.18 * 2f32.powi(z - 5)).collect();
    let scene = SceneImage::Mono {
        y: Plane::from_fn(PATCH * zones.len(), 24, |x, _| zones[x / PATCH]).unwrap(),
    };
    let print = render(&scene, style, 36.0).unwrap().print;
    (0..zones.len())
        .map(|i| {
            let (mut sum, mut n) = (0.0, 0.0);
            for y in 4..20 {
                for x in i * PATCH + 8..(i + 1) * PATCH - 8 {
                    sum += f64::from(print.data()[y * print.width() + x]);
                    n += 1.0;
                }
            }
            sum / n
        })
        .collect()
}

fn style(developer: &str, agitation: AgitationSpec, ev: f64) -> Style {
    let mut s = builtin_styles()[0].clone();
    s.film = "tri-x".into();
    s.developer = developer.into();
    s.development.time_min = None;
    s.development.agitation = agitation;
    s.ev_compensation = ev;
    s.grain.amount = 0.0;
    s
}

const NORMAL: AgitationSpec = AgitationSpec::Intermittent { interval_s: 30.0 };

#[test]
fn stand_develops_longer_than_the_published_time() {
    for dev in ["d76-stock", "rodinal-1+100", "hc110-h"] {
        let normal = style(dev, NORMAL, 0.0).processing().time_min;
        let stand = style(dev, AgitationSpec::Stand, 0.0).processing().time_min;
        let semi = style(dev, AgitationSpec::SemiStand { mid_agitations: 1 }, 0.0)
            .processing()
            .time_min;
        assert!(
            stand > semi && semi > normal,
            "{dev}: {normal} {semi} {stand}"
        );
    }
}

#[test]
fn stand_keeps_mid_grey_and_blacks_and_holds_the_highlights() {
    for dev in ["d76-stock", "rodinal-1+100"] {
        let n = print_values(&style(dev, NORMAL, 0.0));
        let s = print_values(&style(dev, AgitationSpec::Stand, 0.0));
        // Not the flat grey of an underdeveloped negative: black stays black, mid-grey
        // prints as with normal development.
        assert!(s[0] < 0.05, "{dev}: zone 0 at {:.2}", s[0]);
        assert!(
            (s[5] - n[5]).abs() < 0.04,
            "{dev}: mid-grey {:.2} vs {:.2}",
            s[5],
            n[5]
        );
        // Compensation: the brightest zones print darker than with normal agitation.
        assert!(
            s[9] < n[9] - 0.02,
            "{dev}: zone IX {:.2} vs {:.2}",
            s[9],
            n[9]
        );
    }
}

#[test]
fn stand_lifts_an_underexposed_films_shadows() {
    let n = print_values(&style("rodinal-1+100", NORMAL, -2.0));
    let s = print_values(&style("rodinal-1+100", AgitationSpec::Stand, -2.0));
    for z in 3..=4 {
        assert!(s[z] > n[z], "zone {z}: {:.3} vs {:.3}", s[z], n[z]);
    }
    assert!(
        s[10] < n[10],
        "highlights held: {:.2} vs {:.2}",
        s[10],
        n[10]
    );
}
