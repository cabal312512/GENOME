use genome_core::{
    recipe::{Kind, Recipe},
    solve::Constraints,
    *,
};
fn art() -> RgbImage {
    let mut img = RgbImage::new(64, 64, [220, 230, 220]);
    for y in 9..55 {
        for x in 12..52 {
            img.pixels[y * 64 + x] = if x < 24 || y < 21 {
                [24, 100, 90]
            } else {
                [200, 160, 80]
            };
        }
    }
    img
}
#[test]
fn partitions_are_real_bounded_and_versioned() {
    let obj = Objective::new(art(), vec![], 0.);
    for budget in [32, 64, 128, 256, 1024, 4096, 16384] {
        let p = partition::fit(&obj, budget, false);
        let b = encode(&p).unwrap();
        assert!(b.len() <= budget);
        assert_eq!(b[4], 2);
        assert_eq!(parse(&b).unwrap(), p);
        assert_eq!(decode(&b).unwrap().width, 64);
    }
}
#[test]
fn partition_rejects_empty_children_and_trailing_nodes() {
    assert!(partition::validate(&[1, 0, 0, 0, 0, 0, 0, 0], 64, 64).is_err());
    assert!(partition::validate(&[0, 0, 0, 0], 64, 64).is_err());
    let mut b = encode(&partition::fit(
        &Objective::new(art(), vec![], 0.),
        64,
        false,
    ))
    .unwrap();
    b[4] = 1;
    let n = b.len() - 4;
    let crc = format::crc32(&b[..n]);
    b[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(decode(&b).is_err());
}
#[test]
fn fitted_basis_improves_linear_field_at_same_cap() {
    let mut im = RgbImage::new(64, 64, [0; 3]);
    for y in 0..64 {
        for x in 0..64 {
            im.pixels[y * 64 + x] = [(x * 3) as u8, (y * 3) as u8, ((x + y) * 2) as u8];
        }
    }
    let obj = Objective::new(im, vec![], 0.);
    let mut s = Search::new(obj.clone(), 42);
    s.seed_grid(64);
    let old = s.best(64).unwrap();
    let new = Candidate::from_bytes(encode(&advanced::refit(&obj, 64, 24)).unwrap(), &obj).unwrap();
    assert!(new.bytes.len() <= 64);
    assert!(new.metrics.global < old.metrics.global * 0.5);
}
#[test]
fn inverse_constraints_checked_on_decoded_pixels() {
    let obj = Objective::new(art(), vec![], 0.);
    let limits = Constraints {
        global: 0.02,
        region: 0.,
        edge: 0.2,
    };
    let s = solve::inverse(obj, limits, 256, || false).unwrap();
    let best = s.best.unwrap();
    assert!(limits.accepts(&best));
    assert!(best.bytes.len() <= 256);
    assert!(!s.tested.is_empty());
    let mut noisy = RgbImage::new(8, 8, [0; 3]);
    let mut seed = 42u32;
    for p in &mut noisy.pixels {
        for c in p {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            *c = (seed >> 24) as u8;
        }
    }
    let obj = Objective::new(noisy, vec![], 0.);
    let s = solve::inverse(
        obj,
        Constraints {
            global: 0.,
            region: 0.,
            edge: 0.,
        },
        64,
        || false,
    )
    .unwrap();
    assert!(s.best.is_none());
}
#[test]
fn inverse_cancellation_is_not_a_result() {
    let result = solve::inverse(
        Objective::new(art(), vec![], 0.),
        Constraints {
            global: 1.,
            region: 1.,
            edge: 1.,
        },
        16384,
        || true,
    );
    assert!(result.is_err());
}
#[test]
fn exchange_serialization_never_exceeds_current_file() {
    let obj = Objective::new(art(), vec![], 0.);
    let mut s = Search::new(obj.clone(), 42);
    s.seed_grid(256);
    let current = s.best(256).unwrap();
    let proposed = solve::exchange(&current, obj.clone(), || false).unwrap();
    assert!(!proposed.is_empty());
    for c in proposed {
        assert!(c.bytes.len() <= current.bytes.len());
        assert_eq!(decode(&c.bytes).unwrap(), c.image);
        assert_eq!(obj.score(&c.image), c.metrics);
    }
}
fn wave() -> RgbImage {
    let mut image = RgbImage::new(64, 64, [0; 3]);
    for y in 0..64 {
        for x in 0..64 {
            let z = recipe::sine((x * 16 * 5 + y * 16 * 2) as i32);
            image.pixels[y * 64 + x] = [
                (120 + z * 65 / 32767) as u8,
                (135 + z * 30 / 32767) as u8,
                175,
            ];
        }
    }
    image
}
#[test]
fn fitted_recipe_is_not_a_template_and_has_real_editable_parameters() {
    let image = wave();
    let r = recipe::fit_waves(&image, 8).unwrap();
    let Kind::Waves { terms, .. } = &r.kind else {
        panic!()
    };
    assert_eq!((terms[0].x, terms[0].y), (5, 2));
    let obj = Objective::new(image, vec![], 0.);
    assert!(obj.score(&r.render(64, 64, 0).unwrap()).global < 0.15);
    let b = r.encode().unwrap();
    let mut restored = Recipe::decode(&b).unwrap();
    assert_eq!(r, restored);
    restored.density = 2;
    assert_ne!(
        restored.render(64, 64, 0).unwrap(),
        r.render(64, 64, 0).unwrap()
    );
    assert_eq!(b.len(), restored.encode().unwrap().len());
}
#[test]
fn recipe_period_and_animation_are_exact() {
    let mut r = recipe::fit_waves(&wave(), 8).unwrap();
    r.warp = 32;
    r.shear = 2;
    for t in [0, 127, 256, 700, 1024] {
        for k in 0..1024 {
            assert_eq!(r.sample(0, k, t), r.sample(1024, k, t));
            assert_eq!(r.sample(k, 0, t), r.sample(k, 1024, t));
        }
    }
    assert_eq!(
        r.render(64, 64, 0).unwrap(),
        r.render(64, 64, 1024).unwrap()
    );
    assert_ne!(r.render(64, 64, 0).unwrap(), r.render(64, 64, 256).unwrap());
}
#[test]
fn bad_recipe_fields_and_crc_rejected() {
    let r = recipe::fit_waves(&wave(), 3).unwrap();
    let b = r.encode().unwrap();
    for n in 0..b.len() {
        assert!(Recipe::decode(&b[..n]).is_err());
    }
    let mut invalid = b;
    invalid[29] = 128;
    let n = invalid.len() - 4;
    let crc = format::crc32(&invalid[..n]);
    invalid[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(Recipe::decode(&invalid).is_err());
}
#[test]
fn palette_edit_cleanup_and_protection_are_serialized() {
    let mut image = RgbImage::new(16, 16, [230; 3]);
    image.pixels[5 * 16 + 5] = [20; 3];
    image.pixels[10 * 16 + 10] = [20; 3];
    let mut mask = vec![0; 256];
    mask[5 * 16 + 5] = 255;
    let mut r = recipe::fit_cells(&image, &mask, 16, 4).unwrap();
    let before = r.clone();
    assert_eq!(r.cleanup(), 1);
    let Kind::Cells {
        indices, locked, ..
    } = &r.kind
    else {
        panic!()
    };
    assert!(locked[85]);
    assert_ne!(indices[85], indices[0]);
    assert_eq!(Recipe::decode(&r.encode().unwrap()).unwrap(), r);
    assert_ne!(before, r);
}
#[test]
fn mask_crop_keeps_exact_source_pixels() {
    let source = art();
    let mut mask = vec![0; 4096];
    mask[10 * 64 + 10] = 255;
    mask[19 * 64 + 24] = 255;
    let crop = recipe::crop(&source, &mask);
    assert_eq!((crop.width, crop.height), (15, 10));
    assert_eq!(crop.pixels[0], source.pixels[650]);
}

#[test]
fn marked_thin_connection_survives_grid_compilation() {
    let mut source = RgbImage::new(64, 64, [255; 3]);
    let mut mask = vec![0; 4096];
    for y in 0..64 {
        source.pixels[y * 64 + 17] = [0; 3];
        mask[y * 64 + 17] = 255;
    }
    let mut protected = recipe::fit_cells(&source, &mask, 16, 4).unwrap();
    let rendered = protected.render(16, 16, 0).unwrap();
    for y in 0..16 {
        assert_eq!(rendered.pixels[y * 16 + 4], [0; 3]);
    }
    protected.cleanup();
    assert_eq!(protected.render(16, 16, 0).unwrap(), rendered);
    assert_eq!(
        Recipe::decode(&protected.encode().unwrap()).unwrap(),
        protected
    );
}
