use genome_core::{BUDGETS, Objective, Result, Search};
use std::{ffi::OsString, path::Path, sync::Arc, time::Instant};
pub fn run(args: &[OsString]) -> Result<()> {
    let arg = |i: usize| {
        args.get(i)
            .ok_or_else(|| "Missing argument. Run --help".to_string())
    };
    match arg(0)?.to_string_lossy().as_ref() {
        "--research" => return crate::lab::run(args),
        "--fit" => {
            let input = crate::io::load(Path::new(arg(1)?), 256)?.composite([255; 3]);
            let kind = args
                .get(3)
                .map(|s| s.to_string_lossy())
                .unwrap_or("waves".into());
            let number = |i: usize, default: usize| {
                args.get(i)
                    .and_then(|s| s.to_str()?.parse().ok())
                    .unwrap_or(default)
            };
            let recipe = if kind == "cells" {
                genome_core::recipe::fit_cells(&input, &[], number(4, 32), number(5, 8))?
            } else {
                genome_core::recipe::fit_waves(&input, number(4, 32))?
            };
            let bytes = recipe.encode()?;
            crate::io::save_bytes(Path::new(arg(2)?), &bytes)?;
            let rendered = recipe.render(input.width, input.height, 0)?;
            let metrics = Objective::new(input, vec![], 0.).score(&rendered);
            println!(
                "{} B · global {:.6} · edge {:.6}",
                bytes.len(),
                metrics.global,
                metrics.edge
            );
        }
        "--recipe-export" => {
            let recipe = crate::work::read(Path::new(arg(1)?))?;
            let bytes =
                crate::work::export(&recipe, Path::new(arg(3)?), &arg(2)?.to_string_lossy())?;
            println!("{bytes} B");
        }
        "--recipe-batch" => {
            let recipe = crate::work::read(Path::new(arg(1)?))?;
            crate::io::save_bytes(Path::new(arg(2)?), &crate::work::batch(&recipe)?)?;
        }
        "--verify-recipe" => println!(
            "{}",
            crate::work::verify(&crate::work::read(Path::new(arg(1)?))?)?
        ),
        "--inverse" | "--exchange" => return crate::lab::solve_cli(args),
        "--help" => println!(
            "GENOME 0.2\n--encode INPUT OUTPUT.dna BUDGET [STEPS=1200]\n--decode INPUT.dna OUTPUT.png\n--inspect INPUT.dna\n--verify INPUT.dna\n--fit INPUT OUTPUT.grecipe [waves|cells] [TERMS_OR_GRID=32] [COLORS=8]\n--recipe-export INPUT.grecipe recipe|png|html|atlas|svg|palette OUTPUT\n--verify-recipe INPUT.grecipe\n--inverse INPUT OUTPUT.dna GLOBAL REGION EDGE CAP [X0 Y0 X1 Y1]\n--exchange INPUT CURRENT.dna OUTPUT.dna X0 Y0 X1 Y1\n--research FIXTURES OUTPUT_DIRECTORY [STEPS=200] [SEED=42]\n--bench FIXTURES OUTPUT_DIRECTORY [STEPS=400] (legacy search)\nGUI: genome.exe [IMAGE|DNA|GRECIPE] [--demo] [--dark] [--lang en|zh|ja|ko]"
        ),
        "--licenses" => {
            std::io::Write::write_all(&mut std::io::stdout(), crate::NOTICES.as_bytes())
                .map_err(|e| e.to_string())?
        }
        "--decode" | "--decode-raw" => {
            let bytes = crate::io::read_dna(Path::new(arg(1)?))?;
            let img = genome_core::decode(&bytes)?;
            if arg(0)? == "--decode-raw" {
                crate::io::save_bytes(Path::new(arg(2)?), &img.bytes())?;
            } else {
                crate::io::save_png(Path::new(arg(2)?), &img, 1)?;
            }
        }
        "--inspect" => println!(
            "{}",
            genome_core::inspect(&crate::io::read_dna(Path::new(arg(1)?))?)?
        ),
        "--verify" => println!(
            "{}",
            crate::io::verify(&crate::io::read_dna(Path::new(arg(1)?))?)?
        ),
        "--encode" => {
            let budget: usize = arg(3)?
                .to_string_lossy()
                .parse()
                .map_err(|_| "Invalid budget")?;
            if !(32..=16384).contains(&budget) {
                return Err("Budget must be 32..16384".into());
            }
            let steps: usize = args
                .get(4)
                .map(|a| a.to_string_lossy().parse().unwrap_or(1200))
                .unwrap_or(1200)
                .min(100_000);
            let image = crate::io::load(Path::new(arg(1)?), 256)?.composite([255; 3]);
            let start = Instant::now();
            let mut search = Search::new(Objective::new(image, vec![], 4.), 42);
            search.seed_all();
            search.seed_grid(budget);
            search.seed_shapes();
            genome_core::solve::seed_new(&mut search, budget);
            for _ in 0..steps {
                search.step(budget);
            }
            let c = search.best(budget).ok_or("No candidate")?;
            crate::io::save_bytes(Path::new(arg(2)?), &c.bytes)?;
            println!(
                "{} / {} B · error {:.6} · {} candidates · {:.3} s",
                c.bytes.len(),
                budget,
                c.metrics.total,
                search.evaluated,
                start.elapsed().as_secs_f64()
            );
        }
        "--bench" => {
            let input = Path::new(arg(1)?);
            let output = Path::new(arg(2)?);
            std::fs::create_dir_all(output).map_err(|e| e.to_string())?;
            let steps: usize = args
                .get(3)
                .map(|a| a.to_string_lossy().parse().unwrap_or(400))
                .unwrap_or(400)
                .min(100_000);
            let mut report =
                "fixture,budget,used,baseline_error,full_error,candidates,first_ms,total_ms\n"
                    .to_string();
            let mut paths: Vec<_> = std::fs::read_dir(input)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| ["png", "jpg", "webp"].iter().any(|v| e == *v))
                })
                .collect();
            paths.sort();
            for path in paths {
                let name = path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .replace('.', "-");
                let image = crate::io::load(&path, 256)?.composite([255; 3]);
                let obj = Objective::new(image, vec![], 4.);
                let mut ladder = Vec::new();
                let mut carry: Vec<Vec<u8>> = vec![];
                for budget in [64, 128, 256, 1024] {
                    let start = Instant::now();
                    let mut s = Search::new(obj.clone(), 42);
                    let first = start.elapsed().as_secs_f64() * 1000.;
                    s.seed_all();
                    let baseline = s.best(budget).unwrap().metrics.total;
                    for bytes in &carry {
                        s.consider(genome_core::parse(bytes)?);
                    }
                    s.seed_shapes();
                    for _ in 0..steps {
                        s.step(budget);
                    }
                    let total = start.elapsed().as_secs_f64() * 1000.;
                    let c = s.best(budget).unwrap();
                    carry = s.pool.iter().map(|c| c.bytes.clone()).collect();
                    assert!(c.bytes.len() <= budget && c.metrics.total <= baseline);
                    crate::io::save_bytes(&output.join(format!("{name}-{budget}.dna")), &c.bytes)?;
                    ladder.push((budget, c.clone()));
                    report.push_str(&format!(
                        "{name},{budget},{},{baseline:.8},{:.8},{},{first:.3},{total:.3}\n",
                        c.bytes.len(),
                        c.metrics.total,
                        s.evaluated
                    ));
                }
                crate::io::ladder(&output.join(format!("{name}-ladder.png")), &ladder)?;
            }
            std::fs::write(output.join("results.csv"), &report).map_err(|e| e.to_string())?;
            println!("{report}");
        }
        _ => return Err("Unknown command. Run --help".into()),
    }
    Ok(())
}
pub fn solved(pool: &[Arc<genome_core::Candidate>]) -> Vec<(usize, Arc<genome_core::Candidate>)> {
    BUDGETS
        .into_iter()
        .filter_map(|b| {
            pool.iter()
                .filter(|c| c.bytes.len() <= b)
                .min_by(|a, b| a.metrics.total.total_cmp(&b.metrics.total))
                .map(|c| (b, c.clone()))
        })
        .collect()
}
