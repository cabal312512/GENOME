use genome_core::{RgbImage, recipe};
use std::{fs, path::Path};
fn components(image: &RgbImage, dark: bool) -> usize {
    let mut seen = vec![false; image.pixels.len()];
    let mut count = 0;
    for i in 0..seen.len() {
        if seen[i] || (image.pixels[i][0] < 128) != dark {
            continue;
        }
        count += 1;
        let mut stack = vec![i];
        seen[i] = true;
        while let Some(i) = stack.pop() {
            let x = i % image.width;
            let y = i / image.width;
            for (xx, yy) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if xx < image.width && yy < image.height {
                    let j = yy * image.width + xx;
                    if !seen[j] && (image.pixels[j][0] < 128) == dark {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
    }
    count
}
fn save(dir: &Path, name: &str, img: &RgbImage) {
    let mut b = format!("P6\n{} {}\n255\n", img.width, img.height).into_bytes();
    b.extend(img.bytes());
    fs::write(dir.join(format!("{name}.ppm")), b).unwrap();
}
fn main() {
    let dir = Path::new("research/RESULTS/pixel-structure");
    fs::create_dir_all(dir).unwrap();
    let mut csv = "fixture,method,dark_components,light_components,bytes\n".to_string();
    for name in ["line", "hole", "bridge"] {
        let mut source = RgbImage::new(64, 64, [255; 3]);
        for y in 0..64 {
            for x in 0..64 {
                let marked = match name {
                    "line" => x == 17,
                    "hole" => {
                        ((x == 17 || x == 45) && (17..=45).contains(&y))
                            || ((y == 17 || y == 45) && (17..=45).contains(&x))
                    }
                    _ => {
                        ((5..21).contains(&x) || (41..57).contains(&x)) && (20..44).contains(&y)
                            || (20..42).contains(&x) && y == 29
                    }
                };
                if marked {
                    source.pixels[y * 64 + x] = [0; 3];
                }
            }
        }
        save(dir, &format!("{name}-source"), &source);
        let mask: Vec<u8> = source
            .pixels
            .iter()
            .map(|p| if p[0] == 0 { 255 } else { 0 })
            .collect();
        for (method, mask) in [("plain", &[][..]), ("protected", mask.as_slice())] {
            let mut r = recipe::fit_cells(&source, mask, 16, 4).unwrap();
            r.cleanup();
            let image = r.render(16, 16, 0).unwrap();
            let b = r.encode().unwrap();
            fs::write(dir.join(format!("{name}-{method}.grecipe")), &b).unwrap();
            save(dir, &format!("{name}-{method}"), &image);
            csv.push_str(&format!(
                "{name},{method},{},{},{}\n",
                components(&image, true),
                components(&image, false),
                b.len()
            ));
        }
    }
    fs::write(dir.join("results.csv"), csv).unwrap();
}
