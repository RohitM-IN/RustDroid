use super::*;

#[test]
fn a_picture_is_read_back_and_damage_is_refused() {
    let mut canvas = Canvas::new(8, 8);
    canvas.fill(Rect::new(1, 1, 2, 3), 0x0012_3456);
    let picture = Picture::of(&canvas, Rect::new(0, 0, 5, 4));
    let file = picture.encode();
    assert_eq!(Picture::decode(&file), Some(picture));
    assert_eq!(Picture::decode(&file[..file.len() - 1]), None);
    assert_eq!(Picture::decode(b"BM"), None);
    let mut huge = file.clone();
    huge[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Picture::decode(&huge), None);
}

fn png_of(width: u32, height: u32, colour: png::ColorType, bytes: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(colour);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(bytes).unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn a_png_is_read_with_what_shows_through_on_white() {
    let file = png_of(2, 1, png::ColorType::Rgba, &[10, 20, 30, 255, 0, 0, 0, 0]);
    let picture = Picture::decode(&file).unwrap();
    assert_eq!(picture.pixels, [0x000A_141E, 0x00FF_FFFF]);
    assert_eq!(Picture::decode(&file[..20]), None);
}

#[test]
fn a_long_picture_is_made_smaller() {
    let file = png_of(5000, 2, png::ColorType::Grayscale, &[7; 10_000]);
    let picture = Picture::decode(&file).unwrap();
    assert_eq!((picture.width, picture.height), (2500, 1));
    assert_eq!(picture.pixels.len(), 2500);
}

#[test]
fn a_jpeg_is_read() {
    let mut file = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut file, 100);
    let red = [255, 0, 0].repeat(64);
    encoder
        .encode(&red, 8, 8, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    let picture = Picture::decode(&file).unwrap();
    assert_eq!((picture.width, picture.height), (8, 8));
    let pixel = picture.pixels[0];
    assert!(pixel >> 16 > 250 && pixel & 0xFFFF < 0x0505, "{pixel:06x}");
    assert_eq!(Picture::decode(&file[..10]), None);
}

#[test]
fn a_picture_is_measured_and_made_smaller() {
    let file = png_of(600, 300, png::ColorType::Grayscale, &[7; 180_000]);
    assert_eq!(Picture::measure(&file), Some((600, 300)));
    assert_eq!(Picture::measure(b"not a picture"), None);
    let small = Picture::decode(&file).unwrap().shrunk(256);
    assert_eq!((small.width, small.height), (256, 128));
    assert_eq!(small.pixels[0], 0x0007_0707);
    assert_eq!(Picture::measure(&small.encode()), Some((256, 128)));
}

#[test]
fn a_picture_saved_as_a_jpeg_is_nearly_as_it_was() {
    let mut canvas = Canvas::new(16, 16);
    canvas.fill(Rect::new(0, 0, 16, 16), 0x00C0_2040);
    let file = Picture::of(&canvas, Rect::new(0, 0, 16, 8))
        .encode_jpeg()
        .unwrap();
    let picture = Picture::decode(&file).unwrap();
    assert_eq!((picture.width, picture.height), (16, 8));
    let [_, red, green, blue] = picture.pixels[0].to_be_bytes();
    assert!(red.abs_diff(0xC0) < 4 && green.abs_diff(0x20) < 4 && blue.abs_diff(0x40) < 4);
}

fn jpeg_of(width: u16, height: u16, progressive: bool) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut file, 80);
    encoder.set_progressive(progressive);
    let grey = vec![128; usize::from(width) * usize::from(height)];
    encoder
        .encode(&grey, width, height, jpeg_encoder::ColorType::Luma)
        .unwrap();
    file
}

#[test]
fn a_large_jpeg_is_decoded_smaller() {
    // Too many pixels to decode whole, but not at half the size.
    let file = jpeg_of(8001, 3101, false);
    assert_eq!(Picture::measure(&file), Some((8001, 3101)));
    let picture = Picture::decode(&file).unwrap();
    assert_eq!((picture.width, picture.height), (4001, 1551));
    let small = Picture::thumbnail(&file, 256).unwrap();
    assert_eq!((small.width, small.height), (256, 99));
    // A progressive one of that size is left alone.
    assert_eq!(Picture::decode(&jpeg_of(8001, 3101, true)), None);
    let progressive = Picture::thumbnail(&jpeg_of(600, 300, true), 256).unwrap();
    assert_eq!((progressive.width, progressive.height), (256, 128));
}
