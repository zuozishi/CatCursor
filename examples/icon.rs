use catcursor::{Theme, art};
use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
};

fn main() -> image::ImageResult<()> {
    let mut icons = Vec::new();
    for n in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let bytes = art::avatar(Theme::Erbao, n);
        icons.push(IcoFrame::as_png(&bytes, n, n, ExtendedColorType::Rgba8)?);
    }
    IcoEncoder::new(std::fs::File::create("assets/catcursor.ico")?).encode_images(&icons)
}
