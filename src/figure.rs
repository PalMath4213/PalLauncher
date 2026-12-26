//! Loghi e screenshot, ridotti alla misura esatta: il disegno via processore non sfuma da solo
//! e non sa arrotondare gli angoli di un'immagine.
use image::{imageops::FilterType::Lanczos3, RgbaImage};
use slint::{Rgba8Pixel, SharedPixelBuffer};

pub type Figura = SharedPixelBuffer<Rgba8Pixel>;

/// `riempi`: taglia i bordi per coprire tutto; altrimenti l'immagine resta intera, al centro.
pub fn prepara(byte: &[u8], l: u32, a: u32, raggio: f32, riempi: bool) -> Option<Figura> {
    let mut lettore = image::ImageReader::new(std::io::Cursor::new(byte)).with_guessed_format().ok()?;
    let mut limiti = image::Limits::default();
    (limiti.max_image_width, limiti.max_image_height) = (Some(8000), Some(8000));
    lettore.limits(limiti);
    let i = lettore.decode().ok()?;
    let (l, a) = (l.max(1), a.max(1));
    let mut fatta = if riempi {
        // dall'alto: è lì che una finestra si riconosce
        let k = (l as f64 / i.width() as f64).max(a as f64 / i.height() as f64);
        let (ml, ma) = (((i.width() as f64 * k).round() as u32).max(l), ((i.height() as f64 * k).round() as u32).max(a));
        i.resize_exact(ml, ma, Lanczos3).crop_imm((ml - l) / 2, 0, l, a).into_rgba8()
    } else {
        let i = i.resize(l, a, Lanczos3).into_rgba8();
        if i.dimensions() == (l, a) {
            i
        } else {
            let mut tela = RgbaImage::new(l, a);
            image::imageops::replace(&mut tela, &i, ((l - i.width()) / 2).into(), ((a - i.height()) / 2).into());
            tela
        }
    };
    angoli(&mut fatta, raggio);
    Some(SharedPixelBuffer::clone_from_slice(fatta.as_raw(), l, a))
}

fn angoli(i: &mut RgbaImage, r: f32) {
    let (l, a) = (i.width() as f32, i.height() as f32);
    let n = r.ceil() as u32;
    for y in (0..n.min(i.height())).chain(i.height().saturating_sub(n)..i.height()) {
        for x in (0..n.min(i.width())).chain(i.width().saturating_sub(n)..i.width()) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((r - px).max(px - (l - r)).max(0.0), (r - py).max(py - (a - r)).max(0.0));
            let copre = (r + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0);
            let p = i.get_pixel_mut(x, y);
            p.0[3] = (p.0[3] as f32 * copre) as u8;
        }
    }
}
