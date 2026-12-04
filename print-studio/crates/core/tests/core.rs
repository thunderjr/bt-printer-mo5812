use ps_api::{JobOptions, Kind};
use ps_core::{escpos, Bitmap};

#[test]
fn packs_rows_msb_first() {
    let mut b = Bitmap::new(16, 1);
    b.set(0, 0, true); b.set(9, 0, true);
    assert_eq!(b.packed_rows(), vec![vec![0x80, 0x40]]);
}

#[test]
fn raster_job_has_header_bands_and_feed() {
    let b = Bitmap::new(384, 300);
    let p = escpos::raster_job(&b, 3);
    assert!(p.starts_with(b"\x1b@\x1dv0\x00\x30\x00\x80\x00")); // 48 bytes/row, 128-row band
    assert!(p.ends_with(&[0x1b, b'd', 3]));
    assert_eq!(p.len(), 2 + 3 * 8 + 300 * 48 + 3);
}

#[test]
fn cp1252_maps_portuguese_and_reports_others() {
    let (b, bad) = escpos::cp1252("ação é ✓");
    assert_eq!(&b[..4], &[b'a', 0xE7, 0xE3, b'o']);
    assert_eq!(bad, vec!['✓']);
}

#[test]
fn status_bits() {
    assert!(!escpos::is_offline(0x12));
    assert!(escpos::is_offline(0x1a));
    assert!(escpos::is_paper_end(0x72));
    assert!(!escpos::is_paper_end(0x12));
    assert_eq!(escpos::parse_gs_i(b"_2.38\0").as_deref(), Some("2.38"));
}

#[test]
fn shift_moves_right() {
    let mut b = Bitmap::new(8, 1); b.set(0, 0, true);
    assert!(b.shifted(3).get(3, 0));
    assert!(!b.shifted(-1).dots.iter().any(|d| *d));
}

#[test]
fn wraps_at_columns() {
    assert_eq!(ps_core::text::wrap("aaa bbb ccc", 7), "aaa bbb\nccc");
}

#[test]
fn renders_text_to_384_wide() {
    let o = JobOptions { kind: Kind::Text, text: "# Hi\nolá".into(), ..Default::default() };
    let r = ps_core::render(None, &o, 0).unwrap();
    assert_eq!(r.bitmap.width, 384);
    assert!(r.bitmap.height > 30 && r.bitmap.dots.iter().any(|d| *d));
}

#[test]
fn photo_fits_width_and_document_trims() {
    let mut img = image::RgbImage::from_pixel(800, 400, image::Rgb([255, 255, 255]));
    for x in 200..600 { for y in 100..300 { img.put_pixel(x, y, image::Rgb([0, 0, 0])); } }
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let l = ps_core::load::load("doc.png", png.get_ref(), 1).unwrap();
    assert_eq!(l.detected, ps_api::Detected::Document);
    let c = l.content.unwrap();
    assert!(c.x < 200 && c.x > 180 && c.w < 450);
    let r = ps_core::render(Some(&l), &JobOptions { kind: Kind::File, ..Default::default() }, 0).unwrap();
    assert_eq!(r.bitmap.width, 384);
}
