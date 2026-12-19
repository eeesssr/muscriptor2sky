use std::{env, fs, path::PathBuf};
fn main() {
    let cfg = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/app.slint", cfg).unwrap();
    let tree =
        resvg::usvg::Tree::from_data(include_bytes!("ui/logo.svg"), &Default::default()).unwrap();
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut data = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = vec![];
    for size in sizes {
        let mut pix = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
        let zoom = size as f32 / 128.;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(zoom, zoom),
            &mut pix.as_mut(),
        );
        let bytes = pix.encode_png().unwrap();
        data.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        data.extend((bytes.len() as u32).to_le_bytes());
        data.extend(((6 + sizes.len() * 16 + images.len()) as u32).to_le_bytes());
        images.extend(bytes);
    }
    data.extend(images);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.ico");
    fs::write(&path, data).unwrap();
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("ProductName", "m2sky")
        .set("FileDescription", "m2sky • 光遇 15 键乐谱转换器")
        .set("OriginalFilename", "m2sky.exe")
        .compile()
        .unwrap();
}
