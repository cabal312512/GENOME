use genome_core::{
    Result,
    recipe::{Kind, Recipe, SINE},
};
use std::{fs, path::Path};
pub fn read(path: &Path) -> Result<Recipe> {
    use std::io::Read;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut b = vec![];
    file.take(8193)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Recipe::decode(&b)
}
pub struct Export {
    pub text: String,
    pub payload: usize,
    pub resources: usize,
    pub runtime: usize,
}
pub fn html(recipe: &Recipe) -> Result<Export> {
    let bytes = recipe.encode()?;
    let payload = bytes.len();
    let data = format!("{bytes:?}");
    let lut: Vec<_> = SINE
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    let lut = format!("{lut:?}");
    let template = include_str!("../../../assets/player.html");
    let runtime = template.len() - "__DNA__".len() - "__SINE__".len();
    let resources = data.len() + lut.len();
    Ok(Export {
        text: template.replace("__DNA__", &data).replace("__SINE__", &lut),
        payload,
        resources,
        runtime,
    })
}
pub fn svg(recipe: &Recipe) -> Result<Export> {
    recipe.validate()?;
    let Kind::Cells {
        w,
        h,
        palette,
        indices,
        ..
    } = &recipe.kind
    else {
        return Err("SVG is available for palette contours; periodic fields export to HTML".into());
    };
    if recipe.shade != 0 || recipe.warp != 0 || recipe.shear != 0 || recipe.density != 1 {
        return Err("Reset coordinate edits and shading before contour SVG export".into());
    }
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {w} {h}\" shape-rendering=\"crispEdges\">",
        recipe.width, recipe.height
    );
    for (k, color) in palette.iter().enumerate() {
        let mut path = String::new();
        for y in 0..*h as usize {
            let mut x = 0;
            while x < *w as usize {
                if indices[y * *w as usize + x] as usize != k {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < *w as usize && indices[y * *w as usize + x] as usize == k {
                    x += 1;
                }
                path.push_str(&format!("M{start} {y}h{}v1h-{}z", x - start, x - start));
            }
        }
        s.push_str(&format!(
            "<path fill=\"#{:02x}{:02x}{:02x}\" d=\"{path}\"/>",
            color[0], color[1], color[2]
        ));
    }
    s.push_str("</svg>");
    let resources = s.len();
    Ok(Export {
        text: s,
        payload: recipe.encode()?.len(),
        resources,
        runtime: 0,
    })
}
pub fn export(recipe: &Recipe, path: &Path, kind: &str) -> Result<usize> {
    match kind {
        "recipe" => fs::write(path, recipe.encode()?).map_err(|e| e.to_string())?,
        "html" => fs::write(path, html(recipe)?.text).map_err(|e| e.to_string())?,
        "svg" => fs::write(path, svg(recipe)?.text).map_err(|e| e.to_string())?,
        "png" => crate::io::save_png(
            path,
            &recipe.render(recipe.width as usize, recipe.height as usize, 0)?,
            1,
        )?,
        "palette" => {
            let Kind::Cells { palette, .. } = &recipe.kind else {
                return Err("Palette recipe required".into());
            };
            let text = palette
                .iter()
                .map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                .collect::<Vec<_>>()
                .join("\n");
            fs::write(path, text).map_err(|e| e.to_string())?;
        }
        "atlas" => {
            let longest = recipe.width.max(recipe.height) as u32;
            let w = (128 * recipe.width as u32 / longest).max(1);
            let h = (128 * recipe.height as u32 / longest).max(1);
            let frames = 16;
            let mut atlas = image::RgbImage::new(w * 4, h * 4);
            for i in 0..frames {
                let img = recipe.render(w as usize, h as usize, (i * 1024 / frames) as u16)?;
                let buffer = image::RgbImage::from_raw(w, h, img.bytes()).ok_or("Invalid frame")?;
                image::imageops::overlay(
                    &mut atlas,
                    &buffer,
                    ((i % 4) * w) as i64,
                    ((i / 4) * h) as i64,
                );
            }
            atlas
                .save_with_format(path, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
        }
        _ => return Err("Unknown recipe export".into()),
    }
    Ok(fs::metadata(path).map_err(|e| e.to_string())?.len() as usize)
}
pub fn verify(recipe: &Recipe) -> Result<String> {
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = exe
        .parent()
        .ok_or("No executable directory")?
        .join(format!(".genome-recipe-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("only.grecipe"));
            let _ = fs::remove_file(self.0.join("frames.rgb"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    fs::write(dir.join("only.grecipe"), recipe.encode()?).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.args(["--recipe-batch", "only.grecipe", "frames.rgb"])
        .current_dir(&dir)
        .env_clear()
        .env("TEMP", &dir)
        .env("TMP", &dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err("Independent recipe decoder failed".into());
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Recipe verification timed out".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let actual = fs::read(dir.join("frames.rgb")).map_err(|e| e.to_string())?;
    let expected = batch(recipe)?;
    if actual != expected {
        return Err("Independent recipe RGB mismatch".into());
    }
    for i in 0..128 {
        for t in [0, 256, 512, 768] {
            if recipe.sample(0, i * 8, t) != recipe.sample(1024, i * 8, t)
                || recipe.sample(i * 8, 0, t) != recipe.sample(i * 8, 1024, t)
            {
                return Err("Spatial period failed".into());
            }
        }
    }
    if recipe.render(128, 128, 0)? != recipe.render(128, 128, 1024)? {
        return Err("Temporal loop failed".into());
    }
    Ok(format!(
        "{} B · 5 frames · exact RGB · period 0 = 1",
        recipe.encode()?.len()
    ))
}
pub fn batch(recipe: &Recipe) -> Result<Vec<u8>> {
    let mut out = vec![];
    for t in [0, 256, 512, 768, 1024] {
        out.extend(recipe.render(128, 128, t)?.bytes());
    }
    Ok(out)
}
