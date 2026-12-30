use super::*;

fn layer(name: &str) -> Layer {
    Layer {
        kind: kinds().iter().position(|&k| k == name).unwrap(),
        amount: 80,
        size: 1.1,
        wind: -0.4,
        time: 35.,
        base: 8 * 97,
        area: 0,
        texture: 0,
    }
}

#[test]
fn catalog_effects_are_stateless_on_seek() {
    let mut r = Renderer::default();
    assert!(kinds().len() >= 45 && !kinds().contains(&"stop"));
    for &name in kinds() {
        let q = layer(name);
        let first = r
            .render(q, 640)
            .unwrap_or_else(|| panic!("blank {name}"))
            .to_vec();
        let other = r.render(
            Layer {
                base: q.base + 5000,
                area: 1,
                time: 180_000.,
                ..q
            },
            640,
        );
        assert!(other != Some(first.as_slice()), "{name}");
        assert_eq!(r.render(q, 640), Some(first.as_slice()), "seek {name}");
    }
}

#[test]
fn textures_preserve_color_and_are_bounded() {
    let mut r = Renderer::default();
    let mut q = layer("lantern");
    assert!(
        r.texture(0, 12, 12).is_none()
            && r.texture(1, 257, 12).is_none()
            && r.texture(1, 5, 0).is_none()
    );
    let plain = r.render(q, 640).unwrap().to_vec();
    q.texture = 1;
    assert_eq!(r.render(q, 640), Some(plain.as_slice()));
    r.texture(1, 2, 1)
        .unwrap()
        .copy_from_slice(&[255, 0, 0, 255, 0, 255, 0, 0]);
    let pixels = r.render(q, 640).unwrap();
    assert!(pixels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[3] == 0 || (p[0] == 255 && p[1] == 0 && p[2] == 0)));
    for key in 2..=SLOTS as u32 + 1 {
        r.texture(key, 1, 1).unwrap().fill(255);
    }
    assert!(!r.has_texture(1));
    assert_eq!(r.render(q, 640), Some(plain.as_slice()));
}

#[test]
fn grouped_effects_keep_their_anchors_after_changing_layer_or_density() {
    let mut r = Renderer::default();
    for name in [
        "constellation",
        "paper_crane",
        "koi",
        "ripples",
        "aurora",
        "fireworks",
    ] {
        let first = layer(name);
        let pixels = r.render(first, 960).unwrap().to_vec();
        let width = r.width();
        let dense = Layer {
            area: 2,
            time: 83.5,
            amount: 800,
            size: 6.,
            ..first
        };
        r.render(dense, 1920);
        assert!(r.width() <= 480, "unbounded layer {name}");
        r.render(
            Layer {
                amount: 5,
                area: 1,
                ..first
            },
            640,
        );
        assert_eq!(r.render(first, 960), Some(pixels.as_slice()), "{name}");
        assert_eq!(r.width(), width);
    }
}

#[test]
fn invalid_frames_and_extreme_parameters_are_bounded() {
    let mut r = Renderer::default();
    let q = layer("dust");
    for bad in [
        Layer {
            kind: usize::MAX,
            ..q
        },
        Layer { amount: 0, ..q },
        Layer {
            time: f32::NAN,
            ..q
        },
        Layer {
            wind: f32::INFINITY,
            ..q
        },
        Layer { size: -1., ..q },
    ] {
        assert!(r.render(bad, 1920).is_none());
    }
    assert!(r.ambient(0., 0., 0.02, 0., 1920).is_none());
    let first = r.ambient(45., 0.8, 0.3, 0.9, 640).unwrap().to_vec();
    assert_ne!(r.ambient(25., 0.8, 0.3, 0.9, 640), Some(first.as_slice()));
    assert_eq!(r.ambient(45., 0.8, 0.3, 0.9, 640), Some(first.as_slice()));
    assert_eq!(Renderer::layer_width(1920, "lantern", 18, 1., None), 1920);
    assert!(Renderer::layer_width(1920, "lantern", 800, 6., None) <= 128);
    assert!(
        Renderer::layer_width(
            1920,
            "dust",
            800,
            6.,
            Some(&Sprite {
                shape: (1, 256),
                ..Default::default()
            })
        ) <= 128
    );
    assert_eq!(Renderer::resolution(usize::MAX), 1920);
}

#[test]
fn css_hue_wraps_and_alpha_saturates() {
    assert_eq!(hsla(-120., 100., 50., 0.5), 0x0000ff80);
    assert_eq!(hsla(480., 100., 50., 1.), 0x00ff00ff);
    assert_eq!(hsla(0., 100., 50., 1.5), 0xff0000ff);
    assert_eq!(rgba(32, 64, 128, -1.), 0x20408000);
}
