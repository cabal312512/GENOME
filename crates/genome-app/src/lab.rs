use genome_core::{Candidate, Objective, Result, Search, encode};
use std::{ffi::OsString, path::Path, time::Instant};

pub fn solve_cli(args: &[OsString]) -> Result<()> {
    let get = |i: usize| {
        args.get(i)
            .ok_or_else(|| "Missing solver argument".to_string())
    };
    let image = crate::io::load(Path::new(get(1)?), 256)?.composite([255; 3]);
    let is_exchange = get(0)? == "--exchange";
    let mask_start = if is_exchange { 4 } else { 7 };
    let mut mask = vec![0; image.pixels.len()];
    if args.len() >= mask_start + 4 {
        let mut rect = [0.; 4];
        for (i, value) in rect.iter_mut().enumerate() {
            *value = get(mask_start + i)?
                .to_string_lossy()
                .parse::<f32>()
                .map_err(|_| "Invalid normalized ROI")?;
        }
        let [x, y, xx, yy] = genome_core::normalized_rect(
            [rect[0], rect[1]],
            [rect[2], rect[3]],
            image.width,
            image.height,
        );
        for y in y..yy {
            for x in x..xx {
                mask[y * image.width + x] = 255;
            }
        }
    }
    let obj = Objective::new(image, mask, 4.);
    if is_exchange {
        let current = Candidate::from_bytes(crate::io::read_dna(Path::new(get(2)?))?, &obj)?;
        let all = genome_core::solve::exchange(&current, obj, || false)?;
        let best = all.first().ok_or("No alternative")?;
        crate::io::save_bytes(Path::new(get(3)?), &best.bytes)?;
        println!(
            "{} -> {} B; region {:.6} -> {:.6}; global {:.6} -> {:.6}",
            current.bytes.len(),
            best.bytes.len(),
            current.metrics.region,
            best.metrics.region,
            current.metrics.global,
            best.metrics.global
        );
    } else {
        let number = |i| -> Result<f64> {
            get(i)?
                .to_string_lossy()
                .parse()
                .map_err(|_| "Invalid requirement".into())
        };
        let limits = genome_core::solve::Constraints {
            global: number(3)?,
            region: number(4)?,
            edge: number(5)?,
        };
        let max = number(6)? as usize;
        let solution = genome_core::solve::inverse(obj, limits, max, || false)?;
        let c = solution.best.as_ref().unwrap_or(&solution.nearest);
        crate::io::save_bytes(Path::new(get(2)?), &c.bytes)?;
        println!(
            "met={} bytes={} global={:.6} region={:.6} edge={:.6} tested={:?}",
            solution.best.is_some(),
            c.bytes.len(),
            c.metrics.global,
            c.metrics.region,
            c.metrics.edge,
            solution.tested
        );
    }
    Ok(())
}

pub fn run(args: &[OsString]) -> Result<()> {
    if args.len() < 3 {
        return Err("--research INPUT_DIRECTORY OUTPUT_DIRECTORY [STEPS] [SEED]".into());
    }
    let input = Path::new(&args[1]);
    let out = Path::new(&args[2]);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let steps = args
        .get(3)
        .and_then(|s| s.to_str()?.parse::<usize>().ok())
        .unwrap_or(200)
        .min(3000);
    let seed = args
        .get(4)
        .and_then(|s| s.to_str()?.parse::<u64>().ok())
        .unwrap_or(42);
    let mut paths: Vec<_> = std::fs::read_dir(input)
        .map_err(|e| e.to_string())?
        .filter_map(|p| p.ok().map(|v| v.path()))
        .filter(|p| p.extension().is_some_and(|v| v == "png" || v == "jpg"))
        .collect();
    paths.sort();
    let mut csv = "fixture,budget,method,bytes,total,global,edge,region,seconds,seed\n".to_string();
    for path in paths {
        let stem = path.file_stem().unwrap().to_string_lossy();
        let img = crate::io::load(&path, 256)?.composite([255; 3]);
        let obj = Objective::new(img, vec![], 0.);
        crate::io::save_png(&out.join(format!("{stem}-source.png")), &obj.target, 1)?;
        let fixture_start = Instant::now();
        let mut carry = std::collections::HashMap::<&str, Candidate>::new();
        for budget in [64, 128, 256, 1024, 4096, 16384] {
            let mut found = vec![];
            for method in [
                "legacy",
                "refit",
                "midpoint",
                "adaptive",
                "fourier",
                "periodic",
                "hybrid",
                "timed-legacy",
                "timed-hybrid",
            ] {
                if (method == "legacy" || method == "timed-legacy") && budget > 8192 {
                    continue;
                }
                let start = Instant::now();
                let mut c = match method {
                    "legacy" | "hybrid" | "timed-legacy" | "timed-hybrid" => {
                        let mut search = Search::new(obj.clone(), seed);
                        search.seed_all();
                        search.seed_grid(budget);
                        search.seed_shapes();
                        if method == "timed-hybrid" {
                            genome_core::solve::seed_new(&mut search, budget);
                        }
                        if method.starts_with("timed-") {
                            while start.elapsed() < std::time::Duration::from_millis(300) {
                                search.step(budget);
                            }
                        } else {
                            for _ in 0..steps {
                                search.step(budget);
                            }
                        }
                        if method == "hybrid" {
                            genome_core::solve::seed_new(&mut search, budget);
                        }
                        (*search.best(budget).ok_or("Empty frontier")?).clone()
                    }
                    "refit" => {
                        let mut list = vec![];
                        for fraction in [55, 80, 100] {
                            let p = genome_core::advanced::refit(&obj, budget * fraction / 100, 24);
                            let c = Candidate::from_bytes(encode(&p)?, &obj)?;
                            if c.bytes.len() <= budget {
                                list.push(c);
                            }
                        }
                        list.into_iter()
                            .min_by(|a, b| a.metrics.total.total_cmp(&b.metrics.total))
                            .ok_or("No refit")?
                    }
                    "fourier" | "periodic" => {
                        let count = ((budget - 33) / 14).clamp(1, 48);
                        let recipe = if method == "fourier" {
                            genome_core::recipe::fit_waves_base(&obj.target, count)?
                        } else {
                            genome_core::recipe::fit_waves(&obj.target, count)?
                        };
                        let bytes = recipe.encode()?;
                        let image = recipe.render(obj.target.width, obj.target.height, 0)?;
                        let metrics = obj.score(&image);
                        let id = genome_core::fingerprint(&bytes);
                        Candidate {
                            bytes,
                            image,
                            metrics,
                            id,
                            objective_id: obj.id,
                        }
                    }
                    _ => Candidate::from_bytes(
                        encode(&genome_core::partition::fit(
                            &obj,
                            budget,
                            method == "midpoint",
                        ))?,
                        &obj,
                    )?,
                };
                let seconds = start.elapsed().as_secs_f64();
                if let Some(previous) = carry.get(method)
                    && previous.metrics.total < c.metrics.total
                {
                    c = previous.clone();
                }
                carry.insert(method, c.clone());
                let m = c.metrics;
                csv.push_str(&format!(
                    "{stem},{budget},{method},{},{:.8},{:.8},{:.8},{:.8},{seconds:.6},{seed}\n",
                    c.bytes.len(),
                    m.total,
                    m.global,
                    m.edge,
                    m.region
                ));
                let file = out.join(format!("{stem}-{budget}-{method}"));
                crate::io::save_bytes(
                    &file.with_extension(if method == "fourier" || method == "periodic" {
                        "grecipe"
                    } else {
                        "dna"
                    }),
                    &c.bytes,
                )?;
                crate::io::save_png(&file.with_extension("png"), &c.image, 1)?;
                found.push(c);
            }
            let best = found
                .iter()
                .min_by(|a, b| a.metrics.total.total_cmp(&b.metrics.total))
                .unwrap();
            assert!(best.bytes.len() <= budget);
            if fixture_start.elapsed().as_secs() > 60 {
                return Err(format!("Fixture time budget exceeded: {stem}"));
            }
        }
        println!("Finished {stem}");
        std::fs::write(out.join("results.csv"), &csv).map_err(|e| e.to_string())?;
    }
    Ok(())
}
