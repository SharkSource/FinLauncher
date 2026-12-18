mod ajustes;
mod biblioteca;
mod busca_rapida;
mod ladrilho;

pub use biblioteca::executar as biblioteca;
pub use busca_rapida::executar as busca_rapida;

use std::path::Path;
use windows_reactor::{EncodedImage, FontIcon, Image, Stretch, View};

/// Ícone do próprio aplicativo.
fn logotipo() -> EncodedImage {
    EncodedImage::from_static(include_bytes!("../../assets/finlauncher.png"))
}

/// Imagem do item ou, na falta dela, um símbolo genérico.
fn miniatura(imagem: Option<&Path>, lado: f64, esticar: Stretch) -> View {
    match imagem.and_then(|caminho| Image::new().source_file(caminho).ok()) {
        Some(imagem) => imagem.stretch(esticar).into(),
        None => FontIcon::new()
            .glyph("\u{e71b}")
            .font_size(lado * 0.6)
            .opacity(0.7)
            .into(),
    }
}
