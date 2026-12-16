//! Reads the text of an item screenshot with the OCR built into Windows (Windows.Media.Ocr): offline, free, no key.
//! The image never leaves the computer.

use image::{imageops::FilterType, GrayImage, RgbaImage};

/// Tooltip text is light and coloured on a dark background; Windows OCR reads dark text on light best. Takes the
/// brightest channel (so blue and gold text both turn bright), inverts it, and enlarges small crops.
pub fn prepare(img: &RgbaImage, max_dim: u32) -> GrayImage {
    let (w, h) = img.dimensions();
    let mut g = GrayImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let v = p[0].max(p[1]).max(p[2]);
        g.put_pixel(x, y, image::Luma([255 - v]));
    }
    let mut scale = if h.max(w) < 1000 { 2.0 } else { 1.0 };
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

#[cfg(windows)]
pub fn recognize(img: &RgbaImage) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    let run = || -> windows::core::Result<String> {
        let max = OcrEngine::MaxImageDimension().unwrap_or(2600);
        let g = prepare(img, max);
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
pub fn recognize(_img: &RgbaImage) -> Result<String, String> {
    Err("OCR yalnızca Windows'ta / OCR is Windows only".into())
}
