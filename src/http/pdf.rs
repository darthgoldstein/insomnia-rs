//! PDF response bodies drawn as page images, so the preview can show a PDF without a separate viewer.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

/// The most pages the preview draws; a longer document says how many it left out.
pub const MAX_PDF_PAGES: usize = 30;

/// A document's first pages as PNG images.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfPages {
    /// One PNG per drawn page, in order.
    pub pages: Vec<Vec<u8>>,
    /// How many pages the document has, drawn or not.
    pub total: usize,
}

/// Draw the first [`MAX_PDF_PAGES`] pages of a PDF at `scale` pixels per point. A file that is not a PDF, or that the
/// renderer cannot cope with, gives an error rather than a panic.
pub fn render_pdf(bytes: &[u8], scale: f32) -> Result<PdfPages, String> {
    let bytes = bytes.to_vec();
    let drawn = std::panic::catch_unwind(move || {
        let pdf = Pdf::new(bytes).map_err(|e| format!("Not a readable PDF ({e:?})"))?;
        let pages = pdf.pages();
        let cache = RenderCache::new();
        let settings = InterpreterSettings::default();
        let pixmap = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        };
        let pngs = pages
            .iter()
            .take(MAX_PDF_PAGES)
            .map(|page| {
                render(page, &cache, &settings, &RenderSettings::default(), &pixmap)
                    .into_png()
                    .map_err(|e| format!("Could not encode a page ({e})"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PdfPages {
            pages: pngs,
            total: pages.len(),
        })
    });
    drawn.unwrap_or_else(|_| Err("The PDF could not be drawn".into()))
}

impl super::Response {
    /// Whether the content type names a PDF.
    pub fn is_pdf(&self) -> bool {
        self.content_type().contains("application/pdf")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A one-page, 100 by 80 point PDF with a red rectangle near its bottom left and a line of Helvetica text.
    pub(crate) fn tiny_pdf(pages: usize) -> Vec<u8> {
        let content = "1 0 0 rg 10 10 50 30 re f BT /F1 12 Tf 10 60 Td (Hello) Tj ET";
        let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", 4 + i)).collect();
        let mut objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", kids.join(" ")),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        ];
        let font = 4 + pages;
        for _ in 0..pages {
            objs.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 80] /Contents 3 0 R \
                 /Resources << /Font << /F1 {font} 0 R >> >> >>"
            ));
        }
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = vec![];
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offsets {
            out.extend(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    fn decode(png: &[u8]) -> image::RgbaImage {
        image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .expect("a PNG")
            .to_rgba8()
    }

    #[test]
    fn a_page_is_drawn_at_the_requested_scale() {
        let out = render_pdf(&tiny_pdf(1), 2.0).expect("renders");
        assert_eq!(out.total, 1);
        let page = decode(&out.pages[0]);
        assert_eq!(page.dimensions(), (200, 160));
        // PDF y runs up from the bottom; the rectangle spans y 10 to 40 points, so rows 100 to 160 at scale 2.
        assert_eq!(page.get_pixel(60, 130).0, [255, 0, 0, 255], "the red rectangle");
        assert_eq!(
            page.get_pixel(190, 10).0,
            [255, 255, 255, 255],
            "a white page behind it"
        );
        let ink = (20..60)
            .flat_map(|y| (20..120).map(move |x| (x, y)))
            .any(|(x, y)| page.get_pixel(x, y).0[1] < 128);
        assert!(
            ink,
            "the text line (drawn in the same red) leaves ink above the rectangle"
        );
    }

    #[test]
    fn a_long_document_draws_only_its_first_pages() {
        let out = render_pdf(&tiny_pdf(MAX_PDF_PAGES + 2), 0.5).expect("renders");
        assert_eq!(out.total, MAX_PDF_PAGES + 2);
        assert_eq!(out.pages.len(), MAX_PDF_PAGES);
    }

    #[test]
    fn bytes_that_are_not_a_pdf_give_an_error() {
        for bad in [&b""[..], b"hello", b"%PDF-1.4\n1 0 obj\n<<", &tiny_pdf(1)[..40]] {
            let err = render_pdf(bad, 1.0).expect_err("not drawable");
            assert!(!err.is_empty());
        }
    }

    #[test]
    fn the_content_type_decides_whether_a_response_is_a_pdf() {
        let mut res = super::super::Response::default();
        assert!(!res.is_pdf());
        res.headers
            .push(("Content-Type".into(), "application/pdf; name=a.pdf".into()));
        assert!(res.is_pdf());
    }
}
