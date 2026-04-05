use image::{Rgba, RgbaImage};
use std::path::Path;

const TILE: u32 = 32;

fn main() {
    let out = Path::new("assets/sprites");
    std::fs::create_dir_all(out).unwrap();

    generate_tileset(out);
    generate_players(out);
    generate_bomb(out);
    generate_explosion(out);
    generate_powerups(out);

    let audio_out = Path::new("assets/audio");
    std::fs::create_dir_all(audio_out).unwrap();
    generate_audio(audio_out);

    println!("All sprites generated in assets/sprites/");
}

// ---- colors ----
fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba<u8> { Rgba([r, g, b, a]) }
fn rgb(r: u8, g: u8, b: u8) -> Rgba<u8> { rgba(r, g, b, 255) }
const TRANSPARENT: Rgba<u8> = Rgba([0, 0, 0, 0]);

// ---- helpers ----
fn fill_rect(img: &mut RgbaImage, x0: u32, y0: u32, w: u32, h: u32, c: Rgba<u8>) {
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if x < img.width() && y < img.height() {
                img.put_pixel(x, y, c);
            }
        }
    }
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, c: Rgba<u8>) {
    for y in (cy - r)..=(cy + r) {
        for x in (cx - r)..=(cx + r) {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= r * r {
                if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                    img.put_pixel(x as u32, y as u32, c);
                }
            }
        }
    }
}

fn draw_outline(img: &mut RgbaImage, x0: u32, y0: u32, w: u32, h: u32, c: Rgba<u8>) {
    for x in x0..x0 + w {
        if x < img.width() {
            if y0 < img.height() { img.put_pixel(x, y0, c); }
            if y0 + h - 1 < img.height() { img.put_pixel(x, y0 + h - 1, c); }
        }
    }
    for y in y0..y0 + h {
        if y < img.height() {
            if x0 < img.width() { img.put_pixel(x0, y, c); }
            if x0 + w - 1 < img.width() { img.put_pixel(x0 + w - 1, y, c); }
        }
    }
}

// =========================================================================
// Tileset: 3 tiles in a row (empty, wall, brick) each 32x32
// =========================================================================
fn generate_tileset(out: &Path) {
    let mut img = RgbaImage::new(TILE * 3, TILE);

    // Tile 0: Empty ground - sandy with subtle texture
    for y in 0..TILE {
        for x in 0..TILE {
            let v = if (x + y) % 4 == 0 { 185 } else { 195 };
            img.put_pixel(x, y, rgb(v, (v as f32 * 0.9) as u8, (v as f32 * 0.65) as u8));
        }
    }

    // Tile 1: Wall - dark stone with grid pattern
    let ox = TILE;
    fill_rect(&mut img, ox, 0, TILE, TILE, rgb(70, 70, 80));
    // Stone block pattern
    for by in 0..4 {
        for bx in 0..4 {
            let x0 = ox + bx * 8 + if by % 2 == 1 { 4 } else { 0 };
            let y0 = by * 8;
            fill_rect(&mut img, x0, y0, 7, 7, rgb(85, 85, 95));
            // Highlight top-left
            fill_rect(&mut img, x0, y0, 7, 1, rgb(100, 100, 110));
            fill_rect(&mut img, x0, y0, 1, 7, rgb(100, 100, 110));
            // Shadow bottom-right
            fill_rect(&mut img, x0, y0 + 6, 7, 1, rgb(55, 55, 65));
            fill_rect(&mut img, x0 + 6, y0, 1, 7, rgb(55, 55, 65));
        }
    }

    // Tile 2: Brick - brown destructible block
    let ox = TILE * 2;
    fill_rect(&mut img, ox, 0, TILE, TILE, rgb(160, 95, 55));
    // Brick pattern
    for by in 0..4 {
        for bx in 0..2 {
            let x0 = ox + bx * 16 + if by % 2 == 1 { 8 } else { 0 };
            let y0 = by * 8;
            fill_rect(&mut img, x0, y0, 15, 7, rgb(175, 105, 60));
            fill_rect(&mut img, x0, y0, 15, 1, rgb(195, 125, 75));
            fill_rect(&mut img, x0, y0, 1, 7, rgb(195, 125, 75));
            fill_rect(&mut img, x0, y0 + 6, 15, 1, rgb(130, 75, 40));
            fill_rect(&mut img, x0 + 14, y0, 1, 7, rgb(130, 75, 40));
        }
    }

    img.save(out.join("tileset.png")).unwrap();
    println!("  tileset.png (3 tiles: empty, wall, brick)");
}

// =========================================================================
// Players: 4 colors x 4 directions x 3 frames = spritesheet
// Layout: 12 columns (3 frames x 4 dirs) x 4 rows (4 colors)
// =========================================================================
fn generate_players(out: &Path) {
    let colors: [(u8, u8, u8); 4] = [
        (50, 150, 240),  // blue
        (240, 75, 50),   // red
        (50, 215, 75),   // green
        (240, 215, 40),  // yellow
    ];
    let cols = 12; // 4 directions x 3 frames
    let rows = 4;  // 4 player colors
    let mut img = RgbaImage::new(TILE * cols, TILE * rows);

    let knife_blade = rgb(210, 215, 220); // silver blade
    let knife_handle = rgb(90, 60, 30);   // brown handle
    let mouth = rgb(180, 80, 70);

    for (row, &(cr, cg, cb)) in colors.iter().enumerate() {
        let body = rgb(cr, cg, cb);
        let dark = rgb(cr / 2, cg / 2, cb / 2);
        let skin = rgb(240, 200, 170);
        let eye = rgb(30, 30, 30);

        for dir in 0..4u32 {
            for frame in 0..3u32 {
                let col = dir * 3 + frame;
                let ox = col * TILE;
                let oy = row as u32 * TILE;

                // Clear
                fill_rect(&mut img, ox, oy, TILE, TILE, TRANSPARENT);

                // Body (torso) - centered
                let bx = ox + 8;
                let by = oy + 10;
                fill_rect(&mut img, bx, by, 16, 14, body);
                fill_rect(&mut img, bx, by, 16, 2, rgb(
                    cr.saturating_add(30), cg.saturating_add(30), cb.saturating_add(30),
                ));

                match dir {
                    0 => {
                        // === FRONT (Down) — face visible, knife on belt right ===
                        // Head with skin
                        fill_rect(&mut img, ox + 9, oy + 2, 14, 10, skin);
                        // Hair/helmet top
                        fill_rect(&mut img, ox + 9, oy + 1, 14, 3, dark);
                        // Eyes
                        img.put_pixel(ox + 12, oy + 6, eye);
                        img.put_pixel(ox + 13, oy + 6, eye);
                        img.put_pixel(ox + 18, oy + 6, eye);
                        img.put_pixel(ox + 19, oy + 6, eye);
                        // Mouth
                        fill_rect(&mut img, ox + 14, oy + 9, 4, 1, mouth);
                        // Belt line
                        fill_rect(&mut img, bx, oy + 22, 16, 2, dark);
                        // Knife holstered on belt (right side, small dark line)
                        fill_rect(&mut img, ox + 23, oy + 20, 1, 4, knife_handle);
                        fill_rect(&mut img, ox + 24, oy + 19, 1, 3, knife_blade);
                    }
                    1 => {
                        // === BACK (Up) — back of head, no face, knife on back ===
                        // Head fully covered by hair/helmet color
                        fill_rect(&mut img, ox + 9, oy + 2, 14, 10, dark);
                        // Slightly lighter center stripe for hair detail
                        fill_rect(&mut img, ox + 14, oy + 2, 4, 8, rgb(
                            (cr / 2).saturating_add(15),
                            (cg / 2).saturating_add(15),
                            (cb / 2).saturating_add(15),
                        ));
                        // Knife visible on back (small blade shape)
                        fill_rect(&mut img, ox + 15, oy + 12, 1, 4, knife_handle);
                        fill_rect(&mut img, ox + 15, oy + 10, 1, 2, knife_blade);
                        fill_rect(&mut img, ox + 16, oy + 11, 1, 1, knife_blade);
                    }
                    2 => {
                        // === LEFT — side view facing left, knife on belt ===
                        // Head with skin
                        fill_rect(&mut img, ox + 9, oy + 2, 14, 10, skin);
                        // Hair/helmet
                        fill_rect(&mut img, ox + 9, oy + 1, 14, 3, dark);
                        // Side hair
                        fill_rect(&mut img, ox + 20, oy + 1, 3, 6, dark);
                        // One eye on left side
                        img.put_pixel(ox + 10, oy + 6, eye);
                        img.put_pixel(ox + 11, oy + 6, eye);
                        // Knife on belt (left side visible)
                        fill_rect(&mut img, ox + 8, oy + 21, 1, 3, knife_handle);
                        fill_rect(&mut img, ox + 7, oy + 19, 1, 3, knife_blade);
                    }
                    _ => {
                        // === RIGHT — side view facing right, knife on belt ===
                        // Head with skin
                        fill_rect(&mut img, ox + 9, oy + 2, 14, 10, skin);
                        // Hair/helmet
                        fill_rect(&mut img, ox + 9, oy + 1, 14, 3, dark);
                        // Side hair
                        fill_rect(&mut img, ox + 9, oy + 1, 3, 6, dark);
                        // One eye on right side
                        img.put_pixel(ox + 20, oy + 6, eye);
                        img.put_pixel(ox + 21, oy + 6, eye);
                        // Knife on belt (right side visible)
                        fill_rect(&mut img, ox + 23, oy + 21, 1, 3, knife_handle);
                        fill_rect(&mut img, ox + 24, oy + 19, 1, 3, knife_blade);
                    }
                }

                // Legs with walk animation
                let leg_y = oy + 24;
                let leg_offset = match frame {
                    0 => 0i32,
                    1 => 2,
                    _ => -2,
                };
                // Left leg
                fill_rect(&mut img, (ox as i32 + 10 + leg_offset) as u32, leg_y, 5, 6, dark);
                // Right leg
                fill_rect(&mut img, (ox as i32 + 17 - leg_offset) as u32, leg_y, 5, 6, dark);

                // Feet
                fill_rect(&mut img, (ox as i32 + 9 + leg_offset) as u32, leg_y + 5, 7, 2, rgb(60, 40, 30));
                fill_rect(&mut img, (ox as i32 + 16 - leg_offset) as u32, leg_y + 5, 7, 2, rgb(60, 40, 30));
            }
        }
    }

    img.save(out.join("players.png")).unwrap();
    println!("  players.png (4 colors x 4 dirs x 3 frames, front/back distinct + knife)");
}

// =========================================================================
// Bomb: 3 animation frames (pulse)
// =========================================================================
fn generate_bomb(out: &Path) {
    let mut img = RgbaImage::new(TILE * 3, TILE);

    for frame in 0..3u32 {
        let ox = frame * TILE;
        fill_rect(&mut img, ox, 0, TILE, TILE, TRANSPARENT);

        let r = match frame { 0 => 10, 1 => 11, _ => 9 };
        let cx = (ox + TILE / 2) as i32;
        let cy = (TILE / 2 + 2) as i32;

        // Bomb body
        fill_circle(&mut img, cx, cy, r, rgb(30, 30, 35));
        fill_circle(&mut img, cx, cy, r - 2, rgb(45, 45, 50));
        // Highlight
        fill_circle(&mut img, cx - 3, cy - 3, 3, rgb(80, 80, 90));

        // Fuse
        let fy = cy - r;
        img.put_pixel(cx as u32, fy as u32, rgb(140, 100, 50));
        img.put_pixel(cx as u32, (fy - 1) as u32, rgb(140, 100, 50));
        img.put_pixel((cx + 1) as u32, (fy - 2) as u32, rgb(140, 100, 50));

        // Spark
        let spark_c = match frame {
            0 => rgb(255, 200, 50),
            1 => rgb(255, 150, 30),
            _ => rgb(255, 255, 100),
        };
        img.put_pixel((cx + 1) as u32, (fy - 3) as u32, spark_c);
        img.put_pixel((cx + 2) as u32, (fy - 3) as u32, spark_c);
        img.put_pixel((cx + 1) as u32, (fy - 4) as u32, spark_c);
    }

    img.save(out.join("bomb.png")).unwrap();
    println!("  bomb.png (3 frames)");
}

// =========================================================================
// Explosion: 5 frames (expand → fade)
// =========================================================================
fn generate_explosion(out: &Path) {
    let mut img = RgbaImage::new(TILE * 5, TILE);

    for frame in 0..5u32 {
        let ox = frame * TILE;
        fill_rect(&mut img, ox, 0, TILE, TILE, TRANSPARENT);

        let (r, alpha) = match frame {
            0 => (6, 255u8),
            1 => (10, 255),
            2 => (13, 230),
            3 => (14, 180),
            _ => (15, 100),
        };

        let cx = (ox + TILE / 2) as i32;
        let cy = (TILE / 2) as i32;

        // Outer glow
        fill_circle(&mut img, cx, cy, r + 2, rgba(255, 100, 0, alpha / 3));
        // Main fire
        fill_circle(&mut img, cx, cy, r, rgba(255, 160, 30, alpha));
        // Core
        fill_circle(&mut img, cx, cy, r / 2, rgba(255, 240, 100, alpha));
        // Center white
        if frame < 4 {
            fill_circle(&mut img, cx, cy, r / 4, rgba(255, 255, 220, alpha));
        }
    }

    img.save(out.join("explosion.png")).unwrap();
    println!("  explosion.png (5 frames)");
}

// =========================================================================
// Powerups: 7 types in a row
// BombUp, FireUp, SpeedUp, Shield, MegaBomb, Ghost, RemoteBomb
// =========================================================================
fn generate_powerups(out: &Path) {
    let count = 11u32;
    let mut img = RgbaImage::new(TILE * count, TILE);

    let icons: [(Rgba<u8>, &str); 11] = [
        (rgb(230, 130, 30), "B+"),   // 0 BombUp
        (rgb(255, 50, 50), "F+"),    // 1 FireUp
        (rgb(50, 230, 230), "S+"),   // 2 SpeedUp
        (rgb(150, 150, 255), "Sh"),  // 3 Shield
        (rgb(255, 50, 255), "M!"),   // 4 MegaBomb
        (rgb(200, 200, 200), "Gh"),  // 5 Ghost
        (rgb(230, 230, 50), "R!"),   // 6 RemoteBomb
        (rgb(255, 120, 0), "P!"),    // 7 BlastPierce
        (rgb(100, 255, 100), "BG"),  // 8 BigPlayer
        (rgb(0, 200, 255), "S!"),    // 9 SpeedBoost
        (rgb(255, 80, 120), "+1"),   // 10 ExtraLife
    ];

    for (i, (color, _label)) in icons.iter().enumerate() {
        let ox = i as u32 * TILE;
        fill_rect(&mut img, ox, 0, TILE, TILE, TRANSPARENT);
        fill_rect(&mut img, ox + 4, oy(2), 24, 28, rgb(40, 40, 50));
        fill_rect(&mut img, ox + 3, oy(3), 26, 26, rgb(40, 40, 50));
        fill_rect(&mut img, ox + 5, oy(3), 22, 26, *color);
        fill_rect(&mut img, ox + 4, oy(4), 24, 24, *color);
        fill_rect(&mut img, ox + 5, oy(3), 22, 3, lighten(*color));
        draw_powerup_icon(&mut img, ox, i);
    }

    img.save(out.join("powerups.png")).unwrap();
    println!("  powerups.png ({} types)", count);
}

fn oy(y: u32) -> u32 { y }

fn lighten(c: Rgba<u8>) -> Rgba<u8> {
    rgb(
        c[0].saturating_add(40),
        c[1].saturating_add(40),
        c[2].saturating_add(40),
    )
}

fn draw_powerup_icon(img: &mut RgbaImage, ox: u32, kind: usize) {
    let white = rgb(255, 255, 255);
    let cx = ox + 16;
    let cy = 16;
    match kind {
        0 => { // BombUp - small bomb + arrow
            fill_circle(img, cx as i32, cy as i32, 6, rgb(30, 30, 35));
            fill_rect(img, cx + 3, cy - 8, 3, 3, rgb(255, 200, 50));
            // Plus sign
            fill_rect(img, cx - 1, cy - 6, 3, 1, white);
            fill_rect(img, cx, cy - 7, 1, 3, white);
        }
        1 => { // FireUp - flame
            fill_circle(img, cx as i32, (cy + 2) as i32, 5, rgb(255, 100, 0));
            fill_circle(img, cx as i32, cy as i32, 4, rgb(255, 200, 50));
            fill_circle(img, cx as i32, (cy - 1) as i32, 2, rgb(255, 255, 150));
        }
        2 => { // SpeedUp - arrow
            fill_rect(img, cx - 6, cy - 1, 12, 3, white);
            fill_rect(img, cx + 3, cy - 4, 3, 3, white);
            fill_rect(img, cx + 3, cy + 2, 3, 3, white);
        }
        3 => { // Shield - shield shape
            fill_circle(img, cx as i32, cy as i32, 8, rgb(100, 100, 255));
            fill_circle(img, cx as i32, cy as i32, 6, rgb(150, 150, 255));
            fill_rect(img, cx - 2, cy - 4, 5, 2, white);
        }
        4 => { // MegaBomb - big bomb
            fill_circle(img, cx as i32, (cy + 1) as i32, 9, rgb(30, 30, 35));
            fill_circle(img, cx as i32, (cy + 1) as i32, 7, rgb(50, 50, 55));
            fill_rect(img, cx - 1, cy - 9, 3, 3, rgb(255, 100, 0));
            // Exclamation
            fill_rect(img, cx - 1, cy - 3, 3, 5, rgb(255, 50, 50));
            fill_rect(img, cx - 1, cy + 4, 3, 2, rgb(255, 50, 50));
        }
        5 => { // Ghost - ghost shape
            fill_circle(img, cx as i32, (cy - 2) as i32, 7, rgba(200, 200, 200, 180));
            fill_rect(img, cx - 7, cy - 2, 15, 10, rgba(200, 200, 200, 180));
            // Eyes
            fill_rect(img, cx - 4, cy - 3, 3, 3, rgb(30, 30, 30));
            fill_rect(img, cx + 2, cy - 3, 3, 3, rgb(30, 30, 30));
            // Wavy bottom
            for i in 0..5 {
                let bx = cx - 6 + i * 3;
                fill_rect(img, bx, cy + 6 + (i % 2) * 2, 3, 2, rgba(200, 200, 200, 180));
            }
        }
        6 => { // RemoteBomb - bomb with antenna
            fill_circle(img, cx as i32, (cy + 2) as i32, 6, rgb(30, 30, 35));
            fill_rect(img, cx, cy - 7, 1, 5, rgb(180, 180, 180));
            fill_circle(img, cx as i32, (cy - 8) as i32, 2, rgb(255, 50, 50));
            img.put_pixel(cx + 3, cy - 7, rgb(255, 255, 100));
            img.put_pixel(cx - 3, cy - 7, rgb(255, 255, 100));
        }
        7 => { // BlastPierce - arrow through wall
            fill_rect(img, cx - 8, cy - 1, 16, 3, rgb(255, 120, 0));
            fill_rect(img, cx + 5, cy - 4, 3, 3, rgb(255, 120, 0));
            fill_rect(img, cx + 5, cy + 2, 3, 3, rgb(255, 120, 0));
            // Wall symbol being pierced
            fill_rect(img, cx - 2, cy - 6, 4, 4, rgb(100, 100, 110));
            fill_rect(img, cx - 1, cy - 5, 2, 2, rgb(255, 120, 0));
        }
        8 => { // BigPlayer - upward arrows (grow)
            fill_rect(img, cx - 1, cy - 6, 3, 12, rgb(100, 255, 100));
            fill_rect(img, cx - 4, cy - 3, 3, 3, rgb(100, 255, 100));
            fill_rect(img, cx + 2, cy - 3, 3, 3, rgb(100, 255, 100));
            fill_rect(img, cx - 6, cy, 3, 3, rgb(100, 255, 100));
            fill_rect(img, cx + 4, cy, 3, 3, rgb(100, 255, 100));
        }
        9 => { // SpeedBoost - double arrow lightning
            fill_rect(img, cx - 6, cy - 1, 5, 3, rgb(0, 200, 255));
            fill_rect(img, cx, cy - 1, 5, 3, rgb(0, 200, 255));
            fill_rect(img, cx - 3, cy - 4, 3, 3, rgb(0, 200, 255));
            fill_rect(img, cx + 3, cy - 4, 3, 3, rgb(0, 200, 255));
            fill_rect(img, cx - 3, cy + 2, 3, 3, rgb(0, 200, 255));
            fill_rect(img, cx + 3, cy + 2, 3, 3, rgb(0, 200, 255));
        }
        _ => { // ExtraLife - heart
            fill_circle(img, (cx - 3) as i32, (cy - 2) as i32, 4, rgb(255, 80, 120));
            fill_circle(img, (cx + 3) as i32, (cy - 2) as i32, 4, rgb(255, 80, 120));
            // Triangle bottom
            for dy in 0..7 {
                let half_w = 7 - dy;
                fill_rect(img, cx - half_w, cy + dy, (half_w * 2 + 1) as u32, 1, rgb(255, 80, 120));
            }
        }
    }
}

// =========================================================================
// 8-bit Audio Generation
// =========================================================================

const SAMPLE_RATE: u32 = 22050;

fn write_wav(path: &Path, samples: &[i16]) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for &s in samples {
        writer.write_sample(s).unwrap();
    }
    writer.finalize().unwrap();
}

fn square_wave(freq: f32, duration: f32, volume: f32) -> Vec<i16> {
    let n = (SAMPLE_RATE as f32 * duration) as usize;
    let period = SAMPLE_RATE as f32 / freq;
    (0..n).map(|i| {
        let t = i as f32 / period;
        let val = if t.fract() < 0.5 { volume } else { -volume };
        (val * 32767.0) as i16
    }).collect()
}

fn noise_burst(duration: f32, volume: f32) -> Vec<i16> {
    let n = (SAMPLE_RATE as f32 * duration) as usize;
    let mut rng: u32 = 0xDEAD;
    (0..n).map(|_| {
        rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5;
        let val = (rng % 2) as f32 * 2.0 - 1.0;
        (val * volume * 32767.0) as i16
    }).collect()
}

fn freq_sweep(start: f32, end: f32, duration: f32, volume: f32) -> Vec<i16> {
    let n = (SAMPLE_RATE as f32 * duration) as usize;
    let mut phase: f32 = 0.0;
    (0..n).map(|i| {
        let t = i as f32 / n as f32;
        let freq = start + (end - start) * t;
        let decay = 1.0 - t * 0.5;
        phase += freq / SAMPLE_RATE as f32;
        let val = if phase.fract() < 0.5 { volume * decay } else { -volume * decay };
        (val * 32767.0) as i16
    }).collect()
}

fn sfx_mix(a: &[i16], b: &[i16]) -> Vec<i16> {
    let len = a.len().max(b.len());
    (0..len).map(|i| {
        let va = if i < a.len() { a[i] as i32 } else { 0 };
        let vb = if i < b.len() { b[i] as i32 } else { 0 };
        ((va + vb) / 2).clamp(-32768, 32767) as i16
    }).collect()
}

fn sfx_append(a: &mut Vec<i16>, b: &[i16]) {
    a.extend_from_slice(b);
}

fn generate_audio(out: &Path) {
    // 1. Bomb place - short blip
    let p1 = square_wave(220.0, 0.05, 0.4);
    let p2 = square_wave(330.0, 0.05, 0.3);
    let mut bomb_place = p1;
    sfx_append(&mut bomb_place, &p2);
    write_wav(&out.join("bomb_place.wav"), &bomb_place);
    println!("  bomb_place.wav");

    // 2. Explosion - noise + low freq
    let boom_low = square_wave(60.0, 0.3, 0.6);
    let boom_noise = noise_burst(0.3, 0.5);
    let boom_sweep = freq_sweep(400.0, 50.0, 0.2, 0.4);
    let explosion = sfx_mix(&sfx_mix(&boom_low, &boom_noise), &boom_sweep);
    write_wav(&out.join("explosion.wav"), &explosion);
    println!("  explosion.wav");

    // 3. Powerup pickup - ascending arpeggio
    let mut powerup = Vec::new();
    for &freq in &[440.0, 554.0, 659.0, 880.0] {
        sfx_append(&mut powerup, &square_wave(freq, 0.06, 0.3));
    }
    write_wav(&out.join("powerup.wav"), &powerup);
    println!("  powerup.wav");

    // 4. Player death - descending
    let mut death = Vec::new();
    for &freq in &[440.0, 370.0, 311.0, 220.0, 165.0] {
        sfx_append(&mut death, &square_wave(freq, 0.1, 0.4));
    }
    sfx_append(&mut death, &noise_burst(0.15, 0.3));
    write_wav(&out.join("death.wav"), &death);
    println!("  death.wav");

    // 5. Walk step - tiny tick
    let step = square_wave(800.0, 0.02, 0.15);
    write_wav(&out.join("step.wav"), &step);
    println!("  step.wav");

    // 6. Round win - fanfare
    let mut win = Vec::new();
    for &(freq, dur) in &[(523.0f32, 0.1f32), (659.0, 0.1), (784.0, 0.1), (1047.0, 0.3)] {
        sfx_append(&mut win, &square_wave(freq, dur, 0.35));
    }
    write_wav(&out.join("win.wav"), &win);
    println!("  win.wav");

    // 7. Menu select - click
    let select = freq_sweep(600.0, 900.0, 0.08, 0.3);
    write_wav(&out.join("select.wav"), &select);
    println!("  select.wav");

    // 8. Bomb fuse tick
    let tick = square_wave(1200.0, 0.015, 0.2);
    write_wav(&out.join("fuse_tick.wav"), &tick);
    println!("  fuse_tick.wav");

    println!("All audio generated!");
}
