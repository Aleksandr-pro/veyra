fn main() {
    let data = std::fs::read(std::env::args().nth(1).expect("path to Inter Bold")).unwrap();
    let t = fontdue::Font::from_bytes(data, fontdue::FontSettings::default()).unwrap();
    let mut pixels = vec![0u8; 1024 * 384];
    let mut widths = vec![];
    for (i, c) in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ .-/+°%:АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ×"
        .chars()
        .enumerate()
    {
        let (m, a) = t.rasterize(c, 47.);
        widths.push(m.advance_width.round() as u8);
        for y in 0..m.height {
            for x in 0..m.width {
                let px = i % 16 * 64 + (6 + m.xmin) as usize + x;
                let py = i / 16 * 64 + (49 - m.ymin) as usize - m.height + y;
                pixels[py * 1024 + px] = a[y * m.width + x];
            }
        }
    }
    std::fs::write("assets/inter.r8", pixels).unwrap();
    std::fs::write("assets/widths.bin", widths).unwrap();
}
