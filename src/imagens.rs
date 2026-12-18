//! Miniaturas em disco. A interface só decodifica imagens já no tamanho de exibição,
//! o que mantém a memória baixa mesmo com capas originais de 600x900.

use std::fs;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, SIZE};
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICBitmapSource, IWICImagingFactory, IWICPalette, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICBitmapUsePremultipliedAlpha, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IBindCtx};
use windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::core::{HSTRING, Interface, Result};

/// O dobro do tamanho exibido, para continuar nítido em telas com escala de 200%.
const LADO_ICONE: i32 = 96;
const CAPA: (u32, u32) = (264, 396);

pub struct Gerador {
    pasta: PathBuf,
    refazer: bool,
    fabrica: Option<IWICImagingFactory>,
}

impl Gerador {
    pub fn novo(pasta: PathBuf, refazer: bool) -> Self {
        let _ = fs::create_dir_all(&pasta);
        Self {
            pasta,
            refazer,
            fabrica: None,
        }
    }

    pub fn icone_de_caminho(&mut self, id: &str, caminho: &Path) -> Option<PathBuf> {
        self.icone(id, || unsafe {
            SHCreateItemFromParsingName(&HSTRING::from(caminho), None::<&IBindCtx>)
        })
    }

    pub fn icone(
        &mut self,
        id: &str,
        item: impl FnOnce() -> Result<IShellItem>,
    ) -> Option<PathBuf> {
        self.em_cache(id, |fabrica, destino| unsafe {
            let origem: IShellItemImageFactory = item()?.cast()?;
            let tamanho = SIZE {
                cx: LADO_ICONE,
                cy: LADO_ICONE,
            };
            let bitmap = origem.GetImage(tamanho, SIIGBF_ICONONLY)?;
            let resultado = fabrica
                .CreateBitmapFromHBITMAP(
                    bitmap,
                    HPALETTE::default(),
                    WICBitmapUsePremultipliedAlpha,
                )
                .and_then(|imagem| gravar_png(fabrica, &imagem.cast()?, destino));
            let _ = DeleteObject(bitmap.into());
            resultado
        })
    }

    pub fn capa(&mut self, id: &str, origem: &Path) -> Option<PathBuf> {
        self.em_cache(id, |fabrica, destino| unsafe {
            let quadro = fabrica
                .CreateDecoderFromFilename(
                    &HSTRING::from(origem),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )?
                .GetFrame(0)?;
            let reduzida = fabrica.CreateBitmapScaler()?;
            reduzida.Initialize(&quadro, CAPA.0, CAPA.1, WICBitmapInterpolationModeFant)?;
            gravar_png(fabrica, &reduzida.cast()?, destino)
        })
    }

    fn em_cache(
        &mut self,
        id: &str,
        gerar: impl FnOnce(&IWICImagingFactory, &Path) -> Result<()>,
    ) -> Option<PathBuf> {
        let destino = self.pasta.join(format!("{:016x}.png", fnv1a(id)));
        if !self.refazer && destino.is_file() {
            return Some(destino);
        }
        if self.fabrica.is_none() {
            self.fabrica =
                unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                    .ok();
        }
        // Grava ao lado e renomeia: quem estiver lendo nunca vê um PNG pela metade.
        let temporario = destino.with_extension(format!("{}.tmp", std::process::id()));
        let pronto = gerar(self.fabrica.as_ref()?, &temporario).is_ok()
            && fs::rename(&temporario, &destino).is_ok();
        if !pronto {
            let _ = fs::remove_file(&temporario);
        }
        destino.is_file().then_some(destino)
    }
}

unsafe fn gravar_png(
    fabrica: &IWICImagingFactory,
    origem: &IWICBitmapSource,
    destino: &Path,
) -> Result<()> {
    unsafe {
        let convertida = fabrica.CreateFormatConverter()?;
        convertida.Initialize(
            origem,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None::<&IWICPalette>,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let (mut largura, mut altura) = (0, 0);
        convertida.GetSize(&mut largura, &mut altura)?;

        let arquivo = fabrica.CreateStream()?;
        arquivo.InitializeFromFilename(&HSTRING::from(destino), GENERIC_WRITE.0)?;
        let codificador = fabrica.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        codificador.Initialize(&arquivo, WICBitmapEncoderNoCache)?;
        let (mut quadro, mut opcoes) = (None, None);
        codificador.CreateNewFrame(&mut quadro, &mut opcoes)?;
        let quadro = quadro.ok_or_else(windows::core::Error::empty)?;
        quadro.Initialize(opcoes.as_ref())?;
        quadro.SetSize(largura, altura)?;
        let mut formato = GUID_WICPixelFormat32bppBGRA;
        quadro.SetPixelFormat(&mut formato)?;
        quadro.WriteSource(&convertida, std::ptr::null())?;
        quadro.Commit()?;
        codificador.Commit()
    }
}

/// Estável entre versões do Rust, ao contrário do `DefaultHasher`.
fn fnv1a(texto: &str) -> u64 {
    texto.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dimensoes(png: &Path) -> (u32, u32) {
        let bytes = fs::read(png).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let numero = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap());
        (numero(16), numero(20))
    }

    #[test]
    fn gera_icone_e_capa_no_tamanho_do_cache() {
        let _com = crate::com::Apartamento::novo();
        let pasta =
            std::env::temp_dir().join(format!("finlauncher-imagens-{}", std::process::id()));
        let mut gerador = Gerador::novo(pasta.clone(), false);
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());

        let icone = gerador.icone_de_caminho("a", &windows.join("explorer.exe"));
        let icone = icone.map(|png| (dimensoes(&png), png));
        let capa = icone
            .as_ref()
            .and_then(|(_, png)| gerador.capa("b", png))
            .map(|png| dimensoes(&png));
        let invalida = gerador.capa("c", &windows.join("explorer.exe"));
        let sobras = fs::read_dir(&pasta).unwrap().count();
        fs::remove_dir_all(&pasta).unwrap();

        assert_eq!(icone.unwrap().0, (96, 96));
        assert_eq!(capa, Some(CAPA));
        assert_eq!(invalida, None);
        assert_eq!(sobras, 2, "arquivos temporários devem ser removidos");
    }
}
