//! Reads the text of an item screenshot with the OCR built into Windows (Windows.Media.Ocr): offline, free, no key.
//! The image never leaves the computer.

use image::{imageops::FilterType, GrayImage, RgbaImage};

/// How one OCR pass prepares the image: how much to enlarge it, and whether dim text is brightened (gamma 0.6).
/// Each pass loses some coloured lines or digits the others keep (Arkk's 1.0 Warlord Cuirass: the 3x pass reads
/// "+48% of Armour also applies...", the brightened one "+13% to Fire and Chaos Resistances").
#[derive(Clone, Copy)]
pub struct Pass {
    pub scale: f64,
    pub brighten: bool,
}

pub const PASSES: [Pass; 3] =
    [Pass { scale: 2.0, brighten: false }, Pass { scale: 3.0, brighten: false }, Pass { scale: 3.0, brighten: true }];

/// Tooltip text is light and coloured on a dark background; Windows OCR reads dark text on light best. Takes the
/// brightest channel (so blue and gold text both turn bright), inverts it, and enlarges small crops.
pub fn prepare(img: &RgbaImage, max_dim: u32, pass: Pass) -> GrayImage {
    let (w, h) = img.dimensions();
    let mut g = GrayImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let mut v = p[0].max(p[1]).max(p[2]);
        if pass.brighten {
            v = (255.0 * (v as f64 / 255.0).powf(0.6)) as u8;
        }
        g.put_pixel(x, y, image::Luma([255 - v]));
    }
    // a big screenshot is enlarged by half of what a small crop gets
    let mut scale = if h.max(w) < 1000 { pass.scale } else { 1.0 + (pass.scale - 2.0) * 0.5 };
    let longest = w.max(h) as f64 * scale;
    if longest > max_dim as f64 {
        scale *= max_dim as f64 / longest;
    }
    if (scale - 1.0).abs() < 1e-6 {
        return g;
    }
    let nw = ((w as f64 * scale) as u32).max(1);
    let nh = ((h as f64 * scale) as u32).max(1);
    image::imageops::resize(&g, nw, nh, FilterType::CatmullRom)
}

/// Decodes a PNG/JPEG/BMP/WebP file's bytes.
pub fn decode(bytes: &[u8]) -> Result<RgbaImage, String> {
    image::load_from_memory(bytes).map(|i| i.to_rgba8()).map_err(|e| format!("Görüntü okunamadı / image unreadable: {e}"))
}

/// The text of every pass in [PASSES], in order.
pub fn recognize_passes(img: &RgbaImage) -> Result<Vec<String>, String> {
    PASSES.iter().map(|p| recognize(img, *p)).collect()
}

#[cfg(windows)]
pub fn recognize(img: &RgbaImage, pass: Pass) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    let run = || -> windows::core::Result<String> {
        let max = OcrEngine::MaxImageDimension().unwrap_or(2600);
        let g = prepare(img, max, pass);
        let writer = DataWriter::new()?;
        writer.WriteBytes(g.as_raw())?;
        let buf = writer.DetachBuffer()?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Gray8, g.width() as i32, g.height() as i32)?;
        // the game text is English: prefer the English engine, else whatever the user's languages offer
        let engine = Language::CreateLanguage(&HSTRING::from("en-US"))
            .and_then(|l| OcrEngine::TryCreateFromLanguage(&l))
            .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())?;
        let res = engine.RecognizeAsync(&bmp)?.join()?;
        let lines = res.Lines()?;
        let mut out = String::new();
        for i in 0..lines.Size()? {
            out.push_str(&lines.GetAt(i)?.Text()?.to_string());
            out.push('\n');
        }
        Ok(out)
    };
    run().map_err(|e| format!("OCR çalışmadı / OCR failed: {e}"))
}

#[cfg(not(windows))]
pub fn recognize(_img: &RgbaImage, _pass: Pass) -> Result<String, String> {
    Err("OCR yalnızca Windows'ta / OCR is Windows only".into())
}
