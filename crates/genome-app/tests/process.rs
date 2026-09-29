use std::{path::PathBuf, process::Command};
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}
#[test]
fn independent_process_without_original_and_unicode_paths() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/process-test");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_genome");
    let input = dir.join("测试_원본_日本語.png");
    let dna = dir.join("memory.dna");
    std::fs::copy(fixture("astronaut.png"), &input).unwrap();
    let status = Command::new(exe)
        .args(["--encode"])
        .arg(&input)
        .arg(&dna)
        .args(["128", "80"])
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::remove_file(&input).unwrap();
    assert!(std::fs::metadata(&dna).unwrap().len() <= 128);
    assert!(
        Command::new(exe)
            .arg("--verify")
            .arg(&dna)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(exe)
            .arg("--decode")
            .arg(&dna)
            .arg(dir.join("result.png"))
            .status()
            .unwrap()
            .success()
    );
    let mut corrupt = std::fs::read(&dna).unwrap();
    corrupt[12] ^= 1;
    let bad = dir.join("bad.dna");
    std::fs::write(&bad, &corrupt).unwrap();
    assert!(
        !Command::new(exe)
            .arg("--decode")
            .arg(&bad)
            .arg(dir.join("bad.png"))
            .status()
            .unwrap()
            .success()
    );
    corrupt.truncate(11);
    std::fs::write(&bad, &corrupt).unwrap();
    assert!(
        !Command::new(exe)
            .arg("--verify")
            .arg(&bad)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn source_free_recipe_and_standalone_exports() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/recipe-process-test");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_genome");
    let input = dir.join("输入.png");
    std::fs::copy(fixture("astronaut.png"), &input).unwrap();
    let recipe = dir.join("editable.grecipe");
    assert!(
        Command::new(exe)
            .arg("--fit")
            .arg(&input)
            .arg(&recipe)
            .args(["cells", "16", "8"])
            .status()
            .unwrap()
            .success()
    );
    std::fs::remove_file(&input).unwrap();
    assert!(
        Command::new(exe)
            .arg("--verify-recipe")
            .arg(&recipe)
            .current_dir(&dir)
            .env_clear()
            .status()
            .unwrap()
            .success()
    );
    for kind in ["html", "png", "svg", "atlas", "palette"] {
        let output = dir.join(format!("export.{kind}"));
        assert!(
            Command::new(exe)
                .arg("--recipe-export")
                .arg(&recipe)
                .arg(kind)
                .arg(&output)
                .status()
                .unwrap()
                .success()
        );
        assert!(std::fs::metadata(&output).unwrap().len() > 20);
    }
    let mut bad = std::fs::read(&recipe).unwrap();
    bad[10] ^= 1;
    let path = dir.join("bad.grecipe");
    std::fs::write(&path, bad).unwrap();
    assert!(
        !Command::new(exe)
            .arg("--verify-recipe")
            .arg(path)
            .status()
            .unwrap()
            .success()
    );
}
