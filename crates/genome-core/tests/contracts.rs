use genome_core::*;
fn sample() -> RgbImage {
    let mut a = RgbImage::new(32, 24, [0; 3]);
    for y in 0..24 {
        for x in 0..32 {
            a.pixels[y * 32 + x] = [
                (x * 8) as u8,
                (y * 10) as u8,
                if x > 10 && x < 22 && y > 6 && y < 18 {
                    240
                } else {
                    20
                },
            ];
        }
    }
    a
}
fn program() -> Program {
    Program {
        width: 32,
        height: 24,
        background: rgb565([200, 220, 240]),
        ops: vec![
            Op::Gradient {
                vertical: true,
                a: 0,
                b: 65535,
            },
            Op::Grid {
                w: 2,
                h: 2,
                smooth: true,
                colors: vec![0, 0xf800, 0x07e0, 0x001f],
            },
            Op::Rect {
                r: [20, 30, 80, 120],
                color: 0xf800,
                alpha: 170,
            },
            Op::Ellipse {
                r: [80, 10, 150, 150],
                color: 0x07e0,
                alpha: 180,
            },
            Op::Triangle {
                points: [1, 2, 200, 2, 100, 180],
                color: 0x001f,
                alpha: 90,
            },
            Op::Haar {
                r: [0, 0, 255, 255],
                scale: 2,
                coeffs: vec![(0, [3, -2, 1]), (7, [9, 0, -5])],
            },
            Op::Mirror { vertical: false },
        ],
    }
}
#[test]
fn format_round_trip_and_determinism() {
    let p = program();
    let b = encode(&p).unwrap();
    assert_eq!(parse(&b).unwrap(), p);
    assert_eq!(encode(&parse(&b).unwrap()).unwrap(), b);
    assert_eq!(decode(&b).unwrap(), decode(&b).unwrap());
    assert_eq!(b.len(), 16 + 6 + 12 + 8 + 8 + 10 + 15 + 2);
}
#[test]
fn checksum_and_truncation_rejected() {
    let b = encode(&program()).unwrap();
    for n in 0..b.len() {
        assert!(decode(&b[..n]).is_err());
    }
    for i in 0..b.len() {
        let mut bad = b.clone();
        bad[i] ^= 128;
        assert!(decode(&bad).is_err());
    }
}
#[test]
fn invalid_data_rejected_even_with_valid_crc() {
    for (index, value) in [(4, 3), (5, 1), (7, 255), (12, 99), (13, 3)] {
        let mut b = encode(&program()).unwrap();
        b[index] = value;
        let n = b.len() - 4;
        let crc = format::crc32(&b[..n]);
        b[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(decode(&b).is_err());
    }
    let mut p = program();
    p.width = 0;
    assert!(encode(&p).is_err());
    p.width = 513;
    assert!(encode(&p).is_err());
    p.width = 1;
    p.ops = vec![Op::Haar {
        r: [0, 0, 1, 1],
        scale: 0,
        coeffs: vec![(0, [1; 3])],
    }];
    assert!(encode(&p).is_err());
}
#[test]
fn haar_exact_transform_and_clamping() {
    let a = std::array::from_fn(|i| [i as i32 * 8 - 64, i as i32 * 16, 32 - i as i32 * 4]);
    let forward =
        format::forward_haar(a.map(|c| c.map(|v| v as f64))).map(|c| c.map(|v| v.round() as i32));
    assert_eq!(format::inverse_haar(forward), a);
    let p = Program {
        width: 4,
        height: 4,
        background: 0,
        ops: vec![Op::Haar {
            r: [0, 0, 255, 255],
            scale: 64,
            coeffs: vec![(0, [-127, 127, 1])],
        }],
    };
    assert!(
        decode(&encode(&p).unwrap())
            .unwrap()
            .pixels
            .iter()
            .all(|c| *c == [0, 255, 64])
    );
}
#[test]
fn integer_render_golden() {
    let p = Program {
        width: 3,
        height: 1,
        background: 0,
        ops: vec![Op::Gradient {
            vertical: false,
            a: 0,
            b: 65535,
        }],
    };
    assert_eq!(
        decode(&encode(&p).unwrap()).unwrap().pixels,
        vec![[0; 3], [128; 3], [255; 3]]
    );
    let p = Program {
        width: 2,
        height: 2,
        background: 0,
        ops: vec![Op::Rect {
            r: [0, 0, 255, 255],
            color: 65535,
            alpha: 128,
        }],
    };
    assert_eq!(
        decode(&encode(&p).unwrap()).unwrap().pixels,
        vec![[128; 3]; 4]
    );
}
#[test]
fn search_budget_monotonicity_and_fixed_seed() {
    let obj = Objective::new(sample(), vec![], 4.);
    let mut a = Search::new(obj.clone(), 42);
    let mut b = Search::new(obj, 42);
    for s in [&mut a, &mut b] {
        s.seed_all();
        for _ in 0..160 {
            s.step(256);
        }
    }
    let mut last = f64::INFINITY;
    for budget in BUDGETS {
        let c = a.best(budget).unwrap();
        assert!(c.bytes.len() <= budget);
        assert!(c.metrics.total <= last);
        last = c.metrics.total;
        assert_eq!(c.bytes, b.best(budget).unwrap().bytes);
        assert_eq!(c.image, decode(&c.bytes).unwrap());
    }
    for base in &a.baselines {
        assert!(a.best(base.bytes.len()).unwrap().metrics.total <= base.metrics.total);
    }
}
#[test]
fn ablation_bytes_and_error_are_reencoded() {
    let obj = Objective::new(sample(), vec![], 4.);
    let c = Candidate::from_bytes(encode(&program()).unwrap(), &obj).unwrap();
    let entries = ablate(&c, &obj).unwrap();
    assert_eq!(entries.len(), 7);
    assert_eq!(
        entries.iter().map(|e| e.saved_bytes).sum::<usize>() + 16,
        c.bytes.len()
    );
    for e in entries {
        assert_eq!(c.bytes.len() - e.without.bytes.len(), e.saved_bytes);
        assert!(
            (obj.score(&decode(&e.without.bytes).unwrap()).total
                - c.metrics.total
                - e.error_change)
                .abs()
                < 1e-10
        );
    }
}
#[test]
fn region_mapping_and_objective_invalidation() {
    assert_eq!(
        normalized_rect([0.75, 0.8], [0.25, 0.2], 100, 50),
        [25, 10, 75, 40]
    );
    assert_eq!(
        normalized_rect([-1., -1.], [2., 2.], 32, 24),
        [0, 0, 32, 24]
    );
    let target = sample();
    let a = Objective::new(target.clone(), vec![], 4.);
    let mut mask = vec![0; 768];
    mask[10] = 255;
    let b = Objective::new(target.clone(), mask, 4.);
    assert_ne!(a.id, b.id);
    let zero = Objective::new(target, vec![], 4.);
    assert!(zero.score(&sample()).total.is_finite());
    assert_eq!(zero.score(&sample()).total, 0.);
}
#[test]
fn bounded_parser_never_panics_on_random_bytes() {
    let mut n = 1234u64;
    for size in 0..1000 {
        let mut b = vec![0; size];
        for x in &mut b {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            *x = n as u8;
        }
        let _ = decode(&b);
    }
}

#[test]
fn protected_detail_improves_at_fixed_budget() {
    let mut target = RgbImage::new(64, 64, [120, 130, 100]);
    for y in 0..64 {
        for x in 0..64 {
            target.pixels[y * 64 + x] = [(x * 3) as u8, (y * 3) as u8, ((x + y) * 2) as u8];
        }
    }
    let mut mask = vec![0; 4096];
    for y in 26..34 {
        for x in 28..36 {
            target.pixels[y * 64 + x] = if x % 4 < 2 { [250; 3] } else { [8; 3] };
            mask[y * 64 + x] = 255;
        }
    }
    let mut plain = Search::new(Objective::new(target.clone(), vec![], 0.), 42);
    plain.seed_all();
    for _ in 0..600 {
        plain.step(64);
    }
    let mut locked = Search::new(Objective::new(target, mask, 8.), 42);
    locked.seed_all();
    for c in &plain.pool {
        locked.consider(parse(&c.bytes).unwrap());
    }
    for _ in 0..900 {
        locked.step(64);
    }
    let a = plain.best(64).unwrap();
    let b = locked.best(64).unwrap();
    let before = locked.objective.score(&a.image);
    let after = locked.objective.score(&b.image);
    println!(
        "Region: {:.5} -> {:.5}; global: {:.5} -> {:.5}; bytes {} -> {}",
        before.region,
        after.region,
        before.global,
        after.global,
        a.bytes.len(),
        b.bytes.len()
    );
    assert!(after.region < before.region * 0.8);
    assert!(b.bytes.len() <= 64);
}

#[test]
fn mirror_reuses_structure_with_real_byte_savings() {
    let a = Op::Rect {
        r: [0, 0, 128, 255],
        color: 0xf800,
        alpha: 255,
    };
    let p = Program {
        width: 16,
        height: 8,
        background: 0,
        ops: vec![a.clone(), Op::Mirror { vertical: false }],
    };
    let plain = Program {
        width: 16,
        height: 8,
        background: 0,
        ops: vec![
            a,
            Op::Rect {
                r: [128, 0, 128, 255],
                color: 0xf800,
                alpha: 255,
            },
        ],
    };
    let b = encode(&p).unwrap();
    let full = encode(&plain).unwrap();
    assert_eq!(decode(&b).unwrap(), decode(&full).unwrap());
    assert_eq!(full.len() - b.len(), 6);
}

#[test]
fn excessive_render_work_rejected() {
    let p = Program {
        width: 512,
        height: 512,
        background: 0,
        ops: vec![Op::Mirror { vertical: false }; 257],
    };
    assert!(encode(&p).unwrap_err().contains("work limit"));
    let mut p = p;
    p.width = 256;
    let mut bytes = encode(&p).unwrap();
    bytes[6..8].copy_from_slice(&512u16.to_le_bytes());
    let end = bytes.len() - 4;
    let crc = format::crc32(&bytes[..end]);
    bytes[end..].copy_from_slice(&crc.to_le_bytes());
    assert!(decode(&bytes).unwrap_err().contains("work limit"));
}
