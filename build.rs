use std::{env, fs::File, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("deck.ico");
    let mut icon = ico::IconDir::new(ico::ResourceType::Icon);
    for n in [16, 24, 32, 48, 64, 128, 256] {
        let mut rgba = Vec::new();
        for i in 0..n * n {
            let mut count = 0u32;
            let mut black = 0u32;
            for j in 0..16 {
                let x = ((i % n) as f32 + ((j % 4) as f32 + 0.5) / 4.) * 32. / n as f32 - 16.;
                let y = ((i / n) as f32 + ((j / 4) as f32 + 0.5) / 4.) * 32. / n as f32 - 16.;
                if (x.abs() - 8.).max(0.).hypot((y.abs() - 8.).max(0.)) > 7.8 {
                    continue;
                }
                count += 1;
                for (b, h) in [2., 6., 9., 4., 1.5].iter().enumerate() {
                    if (x - 4.5 * (b as f32 - 2.)).hypot((y.abs() - h).max(0.)) < 1.47 {
                        black += 1
                    }
                }
            }
            for (hi, lo) in [(255, 28), (146, 24), (76, 24)] {
                rgba.push((hi - (hi - lo) * black / count.max(1)) as u8);
            }
            rgba.push((count * 255 / 16) as u8);
        }
        let img = ico::IconImage::from_rgba_data(n, n, rgba);
        icon.add_entry(ico::IconDirEntry::encode(&img).unwrap());
    }
    icon.write(File::create(&path).unwrap()).unwrap();
    tauri_winres::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("ProductName", "SpliceDeck")
        .set("FileDescription", "SpliceDeck Audio Recorder")
        .set("OriginalFilename", "SpliceDeck.exe")
        .compile()
        .expect("Windows resource compilation");
}
