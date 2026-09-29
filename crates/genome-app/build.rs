fn main() {
    println!("cargo:rerun-if-changed=../../assets/genome.rc");
    println!("cargo:rerun-if-changed=../../assets/genome.ico");
    embed_resource::compile("../../assets/genome.rc", embed_resource::NONE)
        .manifest_required()
        .expect("Windows icon/resource compilation failed");
}
