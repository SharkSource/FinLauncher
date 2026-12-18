//! Miniaturas em disco. A interface só decodifica imagens já no tamanho de exibição,
//! o que mantém a memória baixa mesmo com capas originais de 600x900.

use crate::{com, dados};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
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
const LADO_ICONE: i32 = 112;
/// Maior tamanho dos ícones antigos. Acima dele, o Shell os devolve dentro de uma moldura.
const LADO_ANTIGO: i32 = 48;
const CAPA: (u32, u32) = (264, 396);

pub struct Gerador {
    pasta: PathBuf,
    refazer: bool,
    fabrica: Option<IWICImagingFactory>,
    usadas: HashSet<PathBuf>,
}

impl Gerador {
    pub fn novo(pasta: PathBuf, refazer: bool) -> Self {
        let _ = fs::create_dir_all(&pasta);
        Self {
            pasta,
            refazer,
            fabrica: None,
            usadas: HashSet::new(),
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
            let mut imagem = extrair(fabrica, &origem, LADO_ICONE)?;
            if tem_moldura(&imagem) {
                imagem = extrair(fabrica, &origem, LADO_ANTIGO)?;
            }
            gravar_png(fabrica, &imagem, destino)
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

    /// Apaga as miniaturas de itens que não existem mais.
    ///
    /// As mais novas que `carencia` ficam: outra janela pode estar varrendo ao mesmo tempo.
    pub fn limpar(&self, carencia: Duration) {
        for arquivo in fs::read_dir(&self.pasta).into_iter().flatten().flatten() {
            let caminho = arquivo.path();
            let nome = arquivo.file_name();
            let nome = nome.to_string_lossy();
            let nossa = nome.len() > 16
                && nome.bytes().take(16).all(|b| b.is_ascii_hexdigit())
                && (nome.ends_with(".png") || nome.ends_with(".tmp"));
            let antiga = arquivo
                .metadata()
                .and_then(|dados| dados.modified())
                .is_ok_and(|data| data.elapsed().is_ok_and(|idade| idade >= carencia));
            if nossa && antiga && !self.usadas.contains(&caminho) {
                let _ = fs::remove_file(caminho);
            }
        }
    }

    fn em_cache(
        &mut self,
        id: &str,
        gerar: impl FnOnce(&IWICImagingFactory, &Path) -> Result<()>,
    ) -> Option<PathBuf> {
        let destino = self.pasta.join(format!("{:016x}.png", fnv1a(id)));
        self.usadas.insert(destino.clone());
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

/// Ícones do Shell, cada um guardado no cache com a chave dada.
pub fn icones_de_arquivos(pedidos: Vec<(String, PathBuf)>) -> Vec<(String, Option<PathBuf>)> {
    // Uma thread própria pode iniciar o COM como o Shell exige.
    std::thread::spawn(move || {
        let _com = com::Apartamento::novo();
        let mut gerador = Gerador::novo(dados::pasta_imagens(), false);
        pedidos
            .into_iter()
            .map(|(chave, caminho)| {
                let imagem = gerador.icone_de_caminho(&chave, &caminho);
                (chave, imagem)
            })
            .collect()
    })
    .join()
    .unwrap_or_default()
}

unsafe fn extrair(
    fabrica: &IWICImagingFactory,
    origem: &IShellItemImageFactory,
    lado: i32,
) -> Result<IWICBitmapSource> {
    unsafe {
        let bitmap = origem.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_ICONONLY)?;
        let imagem = fabrica.CreateBitmapFromHBITMAP(
            bitmap,
            HPALETTE::default(),
            WICBitmapUsePremultipliedAlpha,
        );
        let _ = DeleteObject(bitmap.into());
        imagem?.cast()
    }
}

/// Reconhece o ícone pequeno que o Shell centraliza em um quadro com contorno.
fn tem_moldura(imagem: &IWICBitmapSource) -> bool {
    let (mut largura, mut altura) = (0, 0);
    if unsafe { imagem.GetSize(&mut largura, &mut altura) }.is_err() || largura != altura {
        return false;
    }
    let lado = largura as usize;
    let mut pixels = vec![0u8; lado * lado * 4];
    unsafe { imagem.CopyPixels(std::ptr::null(), largura * 4, &mut pixels) }.is_ok()
        && contorno_vazio(&pixels, lado)
}

/// Contorno desenhado nos quatro lados e nada entre ele e o ícone do centro.
fn contorno_vazio(bgra: &[u8], lado: usize) -> bool {
    let opaco = |x: usize, y: usize| bgra[(y * lado + x) * 4 + 3] != 0;
    let (meio, fim, borda) = (lado / 2, lado - 1, lado / 28);
    let contornado = (0..borda).any(|d| opaco(meio, d))
        && (0..borda).any(|d| opaco(meio, fim - d))
        && (0..borda).any(|d| opaco(d, meio))
        && (0..borda).any(|d| opaco(fim - d, meio));
    let vao = |d: usize| {
        (d..=fim - d)
            .all(|i| !opaco(i, d) && !opaco(i, fim - d) && !opaco(d, i) && !opaco(fim - d, i))
    };
    contornado && (2 * borda..lado / 5).all(vao)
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

    #[test]
    fn reconhece_so_o_icone_emoldurado() {
        const LADO: usize = 112;
        let emoldurado = |cheio: &dyn Fn(usize) -> bool| {
            let mut bgra = vec![0u8; LADO * LADO * 4];
            for y in 0..LADO {
                for x in 0..LADO {
                    let beira = x.min(y).min(LADO - 1 - x).min(LADO - 1 - y);
                    bgra[(y * LADO + x) * 4 + 3] = if cheio(beira) { 255 } else { 0 };
                }
            }
            contorno_vazio(&bgra, LADO)
        };
        assert!(emoldurado(&|beira| beira == 1 || beira >= 32));
        assert!(!emoldurado(&|_| true));
        assert!(!emoldurado(&|beira| beira >= 32));
        assert!(!emoldurado(&|beira| beira == 1 || beira >= 12));
    }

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
        let nomes = [
            "0123456789abcdef.png",
            "0123456789abcdef.9.tmp",
            "alheio.png",
        ];
        for nome in nomes {
            fs::write(pasta.join(nome), b"x").unwrap();
        }
        gerador.limpar(Duration::from_secs(60));
        let na_carencia = fs::read_dir(&pasta).unwrap().count();
        gerador.limpar(Duration::ZERO);
        let depois = fs::read_dir(&pasta).unwrap().count();
        let alheio = pasta.join("alheio.png").is_file();
        fs::remove_dir_all(&pasta).unwrap();

        assert_eq!(icone.unwrap().0, (112, 112));
        assert_eq!(capa, Some(CAPA));
        assert_eq!(invalida, None);
        assert_eq!(sobras, 2, "arquivos temporários devem ser removidos");
        assert_eq!(na_carencia, 5);
        assert_eq!(depois, 3, "só as miniaturas sem dono saem");
        assert!(alheio);
    }
}
