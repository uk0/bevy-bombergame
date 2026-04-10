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

// =========================================================================
// Color helpers
// =========================================================================
fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba<u8> {
    Rgba([r, g, b, a])
}
fn rgb(r: u8, g: u8, b: u8) -> Rgba<u8> {
    rgba(r, g, b, 255)
}
const TRANSPARENT: Rgba<u8> = Rgba([0, 0, 0, 0]);

#[allow(dead_code)]
fn lighten_color(c: Rgba<u8>, amount: u8) -> Rgba<u8> {
    rgba(
        c[0].saturating_add(amount),
        c[1].saturating_add(amount),
        c[2].saturating_add(amount),
        c[3],
    )
}

fn darken_color(c: Rgba<u8>, amount: u8) -> Rgba<u8> {
    rgba(
        c[0].saturating_sub(amount),
        c[1].saturating_sub(amount),
        c[2].saturating_sub(amount),
        c[3],
    )
}

#[allow(dead_code)]
fn mix_color(a: Rgba<u8>, b: Rgba<u8>, t: f32) -> Rgba<u8> {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    rgba(
        (a[0] as f32 * inv + b[0] as f32 * t) as u8,
        (a[1] as f32 * inv + b[1] as f32 * t) as u8,
        (a[2] as f32 * inv + b[2] as f32 * t) as u8,
        (a[3] as f32 * inv + b[3] as f32 * t) as u8,
    )
}

// =========================================================================
// Drawing primitives
// =========================================================================
fn set_pixel(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, c);
    }
}

fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    if x < 0 || y < 0 || (x as u32) >= img.width() || (y as u32) >= img.height() {
        return;
    }
    let ux = x as u32;
    let uy = y as u32;
    if c[3] == 255 {
        img.put_pixel(ux, uy, c);
        return;
    }
    if c[3] == 0 {
        return;
    }
    let bg = img.get_pixel(ux, uy);
    let alpha = c[3] as f32 / 255.0;
    let inv = 1.0 - alpha;
    let r = (c[0] as f32 * alpha + bg[0] as f32 * inv) as u8;
    let g = (c[1] as f32 * alpha + bg[1] as f32 * inv) as u8;
    let b = (c[2] as f32 * alpha + bg[2] as f32 * inv) as u8;
    let a = (c[3] as f32 + bg[3] as f32 * inv).min(255.0) as u8;
    img.put_pixel(ux, uy, rgba(r, g, b, a));
}

fn fill_rect(img: &mut RgbaImage, x0: i32, y0: i32, w: u32, h: u32, c: Rgba<u8>) {
    for dy in 0..h as i32 {
        for dx in 0..w as i32 {
            set_pixel(img, x0 + dx, y0 + dy, c);
        }
    }
}

fn fill_ellipse(img: &mut RgbaImage, cx: i32, cy: i32, rx: i32, ry: i32, c: Rgba<u8>) {
    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let ex = (dx as f32) / (rx as f32);
            let ey = (dy as f32) / (ry as f32);
            if ex * ex + ey * ey <= 1.0 {
                set_pixel(img, cx + dx, cy + dy, c);
            }
        }
    }
}

fn blend_ellipse(img: &mut RgbaImage, cx: i32, cy: i32, rx: i32, ry: i32, c: Rgba<u8>) {
    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let ex = (dx as f32) / (rx as f32);
            let ey = (dy as f32) / (ry as f32);
            if ex * ex + ey * ey <= 1.0 {
                blend_pixel(img, cx + dx, cy + dy, c);
            }
        }
    }
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, c: Rgba<u8>) {
    fill_ellipse(img, cx, cy, r, r, c);
}

fn blend_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, c: Rgba<u8>) {
    blend_ellipse(img, cx, cy, r, r, c);
}

#[allow(dead_code)]
fn draw_line(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgba<u8>) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut x = x0;
    let mut y = y0;
    loop {
        set_pixel(img, x, y, c);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            if x == x1 { break; }
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            if y == y1 { break; }
            err += dx;
            y += sy;
        }
    }
}

/// Simple seeded hash for deterministic "random" patterns
fn hash_pixel(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1274126177));
    h = (h ^ (h >> 13)).wrapping_mul(1103515245);
    h = h ^ (h >> 16);
    h
}

// =========================================================================
// Tileset: 3 tiles in a row (ground, wall, brick) each 32x32
// =========================================================================
fn generate_tileset(out: &Path) {
    let mut img = RgbaImage::new(TILE * 3, TILE);

    draw_ground_tile(&mut img, 0, 0);
    draw_wall_tile(&mut img, TILE as i32, 0);
    draw_brick_tile(&mut img, (TILE * 2) as i32, 0);

    img.save(out.join("tileset.png")).unwrap();
    println!("  tileset.png (3 tiles: ground, wall, brick)");
}

fn draw_ground_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    // Base grass colors - SNES Bomberman green palette
    let grass_base = rgb(56, 140, 56);
    let grass_light = rgb(72, 160, 64);
    let grass_dark = rgb(40, 120, 48);
    let grass_accent = rgb(80, 168, 72);
    let dirt_speck = rgb(120, 96, 56);

    for y in 0..TILE as i32 {
        for x in 0..TILE as i32 {
            let h = hash_pixel(x as u32, y as u32, 42);
            let variation = (h % 100) as u8;
            let c = if variation < 50 {
                grass_base
            } else if variation < 75 {
                grass_light
            } else if variation < 90 {
                grass_dark
            } else if variation < 97 {
                grass_accent
            } else {
                dirt_speck
            };
            set_pixel(img, ox + x, oy + y, c);
        }
    }

    // Add subtle 8x8 tile pattern for texture
    for ty in 0..4 {
        for tx in 0..4 {
            let bx = ox + tx * 8;
            let by = oy + ty * 8;
            let seed = (tx * 7 + ty * 13) as u32;
            // Occasional small grass tufts
            if hash_pixel(tx as u32, ty as u32, 99) % 3 == 0 {
                let gx = bx + (hash_pixel(tx as u32, ty as u32, 77) % 6) as i32 + 1;
                let gy = by + (hash_pixel(tx as u32, ty as u32, 88) % 6) as i32 + 1;
                set_pixel(img, gx, gy, rgb(48, 152, 48));
                set_pixel(img, gx, gy - 1, rgb(64, 168, 56));
                if seed % 2 == 0 {
                    set_pixel(img, gx + 1, gy - 1, rgb(56, 160, 52));
                }
            }
        }
    }
}

fn draw_wall_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    // Solid metal/stone block - immovable, 3D beveled
    let face = rgb(100, 105, 115);
    let highlight = rgb(145, 150, 160);
    let mid_hi = rgb(120, 125, 135);
    let shadow = rgb(60, 62, 70);
    let deep_shadow = rgb(45, 47, 55);
    let rivet = rgb(80, 82, 90);
    let rivet_hi = rgb(135, 138, 148);

    // Fill base face
    fill_rect(img, ox, oy, TILE, TILE, face);

    // Top edge highlight (2px)
    fill_rect(img, ox, oy, TILE, 1, highlight);
    fill_rect(img, ox, oy + 1, TILE, 1, mid_hi);

    // Left edge highlight (2px)
    fill_rect(img, ox, oy, 1, TILE, highlight);
    fill_rect(img, ox + 1, oy, 1, TILE, mid_hi);

    // Bottom edge shadow (2px)
    fill_rect(img, ox, oy + 31, TILE, 1, deep_shadow);
    fill_rect(img, ox, oy + 30, TILE, 1, shadow);

    // Right edge shadow (2px)
    fill_rect(img, ox + 31, oy, 1, TILE, deep_shadow);
    fill_rect(img, ox + 30, oy, 1, TILE, shadow);

    // Inner bevel - second layer
    fill_rect(img, ox + 3, oy + 3, 26, 26, rgb(90, 94, 104));
    fill_rect(img, ox + 3, oy + 3, 26, 1, rgb(110, 115, 125));
    fill_rect(img, ox + 3, oy + 3, 1, 26, rgb(110, 115, 125));
    fill_rect(img, ox + 3, oy + 28, 26, 1, rgb(70, 72, 80));
    fill_rect(img, ox + 28, oy + 3, 1, 26, rgb(70, 72, 80));

    // Center cross-hatch pattern
    for i in 0..5 {
        let px = ox + 8 + i * 4;
        let py = oy + 8 + i * 4;
        // Diagonal lines suggest engraving
        set_pixel(img, px, oy + 8, rivet);
        set_pixel(img, ox + 8, py, rivet);
    }

    // Corner rivets (4 corners of the inner square)
    let rivet_positions = [(7, 7), (24, 7), (7, 24), (24, 24)];
    for &(rx, ry) in &rivet_positions {
        set_pixel(img, ox + rx, oy + ry, rivet);
        set_pixel(img, ox + rx + 1, oy + ry, rivet);
        set_pixel(img, ox + rx, oy + ry + 1, rivet);
        set_pixel(img, ox + rx + 1, oy + ry + 1, rivet);
        // Rivet highlight
        set_pixel(img, ox + rx, oy + ry, rivet_hi);
    }

    // Center cross detail
    fill_rect(img, ox + 14, oy + 10, 4, 12, rgb(82, 85, 95));
    fill_rect(img, ox + 10, oy + 14, 12, 4, rgb(82, 85, 95));
    // Cross highlight
    fill_rect(img, ox + 14, oy + 10, 4, 1, rgb(105, 108, 118));
    fill_rect(img, ox + 10, oy + 14, 1, 4, rgb(105, 108, 118));
}

fn draw_brick_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    // Destructible brown brick with mortar lines
    let mortar = rgb(160, 148, 128);

    // Fill entire tile with mortar color first
    fill_rect(img, ox, oy, TILE, TILE, mortar);

    // Brick colors
    let brick_base = rgb(180, 110, 60);
    let brick_hi = rgb(200, 135, 80);
    let brick_shadow = rgb(140, 82, 42);
    let brick_dark = rgb(120, 68, 32);

    // Brick layout: alternating rows offset by half
    let brick_w = 14;
    let brick_h = 6;

    for row in 0..5 {
        let offset = if row % 2 == 1 { 7 } else { 0 };
        let by = oy + row * (brick_h + 1) as i32;
        for col in -1..3 {
            let bx = ox + col * (brick_w + 1) as i32 + offset;

            // Main brick face
            fill_rect(img, bx + 1, by + 1, brick_w as u32, brick_h as u32, brick_base);

            // Top highlight (1px)
            fill_rect(img, bx + 1, by + 1, brick_w as u32, 1, brick_hi);
            // Left highlight
            fill_rect(img, bx + 1, by + 1, 1, brick_h as u32, brick_hi);

            // Bottom shadow
            fill_rect(img, bx + 1, by + brick_h, brick_w as u32, 1, brick_shadow);
            // Right shadow
            fill_rect(img, bx + brick_w, by + 1, 1, brick_h as u32, brick_shadow);

            // Inner texture variation
            let seed = (row * 5 + col + 3) as u32;
            if hash_pixel(col as u32, row as u32, seed) % 3 == 0 {
                // Small crack or color variation
                let cx = bx + 3 + (hash_pixel(row as u32, col as u32, 55) % 8) as i32;
                let cy = by + 2 + (hash_pixel(col as u32, row as u32, 66) % 3) as i32;
                set_pixel(img, cx, cy, brick_dark);
                set_pixel(img, cx + 1, cy, brick_shadow);
            }
        }
    }

    // Outer edge darkening for depth
    for i in 0..TILE as i32 {
        blend_pixel(img, ox + i, oy, rgba(0, 0, 0, 30));
        blend_pixel(img, ox + i, oy + 31, rgba(0, 0, 0, 50));
        blend_pixel(img, ox, oy + i, rgba(0, 0, 0, 30));
        blend_pixel(img, ox + 31, oy + i, rgba(0, 0, 0, 50));
    }
}

// =========================================================================
// Players: 4 colors x 4 directions x 3 frames
// Layout: 12 columns (4 dirs x 3 frames) x 4 rows (4 colors)
// Classic Bomberman: white body, colored accents
// =========================================================================
fn generate_players(out: &Path) {
    // Accent colors: White/Blue, Red, Green, Yellow
    let accent_colors: [(u8, u8, u8); 4] = [
        (60, 120, 220),  // Blue accents
        (220, 50, 40),   // Red accents
        (40, 180, 60),   // Green accents
        (230, 200, 40),  // Yellow accents
    ];

    let cols = 12u32;
    let rows = 4u32;
    let mut img = RgbaImage::new(TILE * cols, TILE * rows);

    for (row, &(ar, ag, ab)) in accent_colors.iter().enumerate() {
        let accent = rgb(ar, ag, ab);
        let accent_dark = darken_color(accent, 50);

        for dir in 0..4u32 {
            for frame in 0..3u32 {
                let col = dir * 3 + frame;
                let ox = (col * TILE) as i32;
                let oy = (row as u32 * TILE) as i32;

                // Clear tile
                fill_rect(&mut img, ox, oy, TILE, TILE, TRANSPARENT);

                draw_bomberman(
                    &mut img, ox, oy, dir, frame, accent, accent_dark,
                );
            }
        }
    }

    img.save(out.join("players.png")).unwrap();
    println!("  players.png (4 colors x 4 dirs x 3 frames)");
}

fn draw_bomberman(
    img: &mut RgbaImage,
    ox: i32,
    oy: i32,
    dir: u32,
    frame: u32,
    accent: Rgba<u8>,
    accent_dark: Rgba<u8>,
) {
    let white = rgb(240, 240, 240);
    let white_shade = rgb(210, 210, 215);
    let white_shadow = rgb(185, 185, 192);
    let black = rgb(20, 20, 25);
    let eye_white = rgb(255, 255, 255);
    let skin = rgb(250, 210, 180);
    let shoe = rgb(50, 45, 40);
    let shoe_hi = rgb(75, 68, 60);

    // Body bob for walk animation
    let body_bob: i32 = match frame {
        1 => -1,
        _ => 0,
    };

    let cx = ox + 16; // center x
    let head_cy = oy + 9 + body_bob;
    let body_top = oy + 16 + body_bob;

    // --- Antenna ---
    let ant_x = cx;
    let ant_top = oy + 1 + body_bob;
    set_pixel(img, ant_x, ant_top, accent);
    set_pixel(img, ant_x, ant_top + 1, accent);
    set_pixel(img, ant_x, ant_top + 2, accent_dark);
    // Antenna ball
    set_pixel(img, ant_x - 1, ant_top, accent);
    set_pixel(img, ant_x + 1, ant_top, accent);

    // --- Head (large round, ~13px diameter) ---
    fill_ellipse(img, cx, head_cy, 7, 6, white);
    // Head shading - darker on bottom
    for dx in -6..=6 {
        for dy in 3..=6 {
            let ex = (dx as f32) / 7.0;
            let ey = (dy as f32) / 6.0;
            if ex * ex + ey * ey <= 1.0 {
                blend_pixel(img, cx + dx, head_cy + dy, rgba(0, 0, 0, 25));
            }
        }
    }
    // Head highlight - top-left
    set_pixel(img, cx - 3, head_cy - 4, rgb(255, 255, 255));
    set_pixel(img, cx - 2, head_cy - 4, rgb(255, 255, 255));
    set_pixel(img, cx - 4, head_cy - 3, rgb(250, 250, 255));

    // --- Face details based on direction ---
    match dir {
        0 => {
            // FRONT (Down) - face visible
            // Eyes
            fill_rect(img, cx - 4, head_cy - 1, 2, 3, eye_white);
            fill_rect(img, cx + 3, head_cy - 1, 2, 3, eye_white);
            // Pupils
            set_pixel(img, cx - 3, head_cy, black);
            set_pixel(img, cx - 3, head_cy + 1, black);
            set_pixel(img, cx + 3, head_cy, black);
            set_pixel(img, cx + 3, head_cy + 1, black);
            // Mouth - small line
            set_pixel(img, cx - 1, head_cy + 3, rgb(180, 100, 80));
            set_pixel(img, cx, head_cy + 3, rgb(180, 100, 80));
            set_pixel(img, cx + 1, head_cy + 3, rgb(180, 100, 80));
        }
        1 => {
            // BACK (Up) - back of head
            // Colored band on back of head
            fill_rect(img, cx - 4, head_cy + 1, 9, 2, accent);
            // Subtle head back detail
            set_pixel(img, cx, head_cy - 2, white_shade);
        }
        2 => {
            // LEFT - profile
            // Eye on left side
            fill_rect(img, cx - 4, head_cy - 1, 2, 3, eye_white);
            set_pixel(img, cx - 4, head_cy, black);
            set_pixel(img, cx - 4, head_cy + 1, black);
            // Mouth
            set_pixel(img, cx - 5, head_cy + 3, rgb(180, 100, 80));
            set_pixel(img, cx - 4, head_cy + 3, rgb(180, 100, 80));
        }
        _ => {
            // RIGHT - profile
            // Eye on right side
            fill_rect(img, cx + 3, head_cy - 1, 2, 3, eye_white);
            set_pixel(img, cx + 4, head_cy, black);
            set_pixel(img, cx + 4, head_cy + 1, black);
            // Mouth
            set_pixel(img, cx + 4, head_cy + 3, rgb(180, 100, 80));
            set_pixel(img, cx + 5, head_cy + 3, rgb(180, 100, 80));
        }
    }

    // --- Body (white torso with accent belt) ---
    // Main torso
    fill_rect(img, cx - 5, body_top, 11, 7, white);
    // Torso shading
    fill_rect(img, cx - 5, body_top, 11, 1, white_shade); // top edge under head shadow
    fill_rect(img, cx - 5, body_top + 5, 1, 2, white_shadow);
    fill_rect(img, cx + 5, body_top + 5, 1, 2, white_shadow);

    // Accent colored belt/waist band
    fill_rect(img, cx - 5, body_top + 5, 11, 2, accent);
    fill_rect(img, cx - 5, body_top + 6, 11, 1, accent_dark);

    // Arms (small stubs)
    match dir {
        2 => {
            // Facing left - left arm visible
            fill_rect(img, cx - 7, body_top + 1, 2, 4, white);
            fill_rect(img, cx - 7, body_top + 4, 2, 1, skin);
        }
        3 => {
            // Facing right - right arm visible
            fill_rect(img, cx + 6, body_top + 1, 2, 4, white);
            fill_rect(img, cx + 6, body_top + 4, 2, 1, skin);
        }
        _ => {
            // Front/back - both arms
            fill_rect(img, cx - 7, body_top + 1, 2, 4, white);
            fill_rect(img, cx - 7, body_top + 4, 2, 1, skin);
            fill_rect(img, cx + 6, body_top + 1, 2, 4, white);
            fill_rect(img, cx + 6, body_top + 4, 2, 1, skin);
        }
    }

    // --- Legs with walk animation ---
    let leg_y = body_top + 7;
    let leg_offset: i32 = match frame {
        0 => 0,
        1 => 2,
        _ => -2,
    };

    // Left leg
    fill_rect(img, cx - 4 + leg_offset, leg_y, 3, 4, white);
    fill_rect(img, cx - 4 + leg_offset, leg_y + 2, 3, 2, accent_dark);
    // Right leg
    fill_rect(img, cx + 2 - leg_offset, leg_y, 3, 4, white);
    fill_rect(img, cx + 2 - leg_offset, leg_y + 2, 3, 2, accent_dark);

    // Shoes
    let shoe_y = leg_y + 4;
    fill_rect(img, cx - 5 + leg_offset, shoe_y, 4, 2, shoe);
    set_pixel(img, cx - 5 + leg_offset, shoe_y, shoe_hi);
    fill_rect(img, cx + 1 - leg_offset, shoe_y, 4, 2, shoe);
    set_pixel(img, cx + 1 - leg_offset, shoe_y, shoe_hi);
}

// =========================================================================
// Bomb: 3 animation frames (pulse)
// Classic round black bomb with fuse and cross detail
// =========================================================================
fn generate_bomb(out: &Path) {
    let mut img = RgbaImage::new(TILE * 3, TILE);

    for frame in 0..3u32 {
        let ox = (frame * TILE) as i32;
        fill_rect(&mut img, ox, 0, TILE, TILE, TRANSPARENT);
        draw_bomb_frame(&mut img, ox, 0, frame);
    }

    img.save(out.join("bomb.png")).unwrap();
    println!("  bomb.png (3 frames)");
}

fn draw_bomb_frame(img: &mut RgbaImage, ox: i32, oy: i32, frame: u32) {
    let bomb_black = rgb(25, 25, 30);
    let bomb_body = rgb(40, 40, 48);
    let bomb_hi = rgb(75, 75, 88);
    let bomb_ridge = rgb(55, 55, 65);
    let fuse_color = rgb(150, 110, 55);
    let fuse_dark = rgb(110, 80, 40);

    let cx = ox + 16;
    let cy = oy + 18;

    // Bomb radius pulses
    let r: i32 = match frame {
        0 => 10,
        1 => 11,
        _ => 9,
    };

    // Shadow under bomb
    blend_ellipse(img, cx, cy + r - 1, r - 1, 3, rgba(0, 0, 0, 60));

    // Main bomb body
    fill_circle(img, cx, cy, r, bomb_black);
    fill_circle(img, cx, cy, r - 1, bomb_body);

    // Cross-shaped ridges on bomb
    fill_rect(img, cx - r + 2, cy - 1, (2 * r - 3) as u32, 3, bomb_ridge);
    fill_rect(img, cx - 1, cy - r + 2, 3, (2 * r - 3) as u32, bomb_ridge);

    // Specular highlight (top-left)
    fill_circle(img, cx - 3, cy - 3, 3, bomb_hi);
    set_pixel(img, cx - 4, cy - 4, rgb(110, 110, 125));
    set_pixel(img, cx - 2, cy - 4, rgb(95, 95, 108));

    // Fuse
    let fuse_base_y = cy - r;
    set_pixel(img, cx, fuse_base_y, fuse_color);
    set_pixel(img, cx, fuse_base_y - 1, fuse_color);
    set_pixel(img, cx + 1, fuse_base_y - 2, fuse_color);
    set_pixel(img, cx + 1, fuse_base_y - 3, fuse_dark);
    set_pixel(img, cx + 2, fuse_base_y - 3, fuse_dark);

    // Spark at tip - changes each frame
    let spark_x = cx + 2;
    let spark_y = fuse_base_y - 4;
    match frame {
        0 => {
            // Yellow spark
            set_pixel(img, spark_x, spark_y, rgb(255, 230, 50));
            set_pixel(img, spark_x + 1, spark_y, rgb(255, 200, 30));
            set_pixel(img, spark_x, spark_y - 1, rgb(255, 255, 120));
            set_pixel(img, spark_x - 1, spark_y, rgb(255, 180, 20));
        }
        1 => {
            // Orange spark
            set_pixel(img, spark_x, spark_y, rgb(255, 160, 30));
            set_pixel(img, spark_x - 1, spark_y - 1, rgb(255, 200, 50));
            set_pixel(img, spark_x + 1, spark_y - 1, rgb(255, 140, 20));
            set_pixel(img, spark_x, spark_y - 1, rgb(255, 120, 10));
        }
        _ => {
            // White-hot spark
            set_pixel(img, spark_x, spark_y, rgb(255, 255, 200));
            set_pixel(img, spark_x + 1, spark_y, rgb(255, 240, 150));
            set_pixel(img, spark_x, spark_y - 1, rgb(255, 255, 255));
            set_pixel(img, spark_x - 1, spark_y - 1, rgb(255, 220, 100));
            set_pixel(img, spark_x + 1, spark_y - 1, rgb(255, 200, 80));
        }
    }
}

// =========================================================================
// Explosion: 5 frames (expand -> fade)
// Classic cross-shaped explosion with bright core
// =========================================================================
fn generate_explosion(out: &Path) {
    let mut img = RgbaImage::new(TILE * 5, TILE);

    for frame in 0..5u32 {
        let ox = (frame * TILE) as i32;
        fill_rect(&mut img, ox, 0, TILE, TILE, TRANSPARENT);
        draw_explosion_frame(&mut img, ox, 0, frame);
    }

    img.save(out.join("explosion.png")).unwrap();
    println!("  explosion.png (5 frames)");
}

fn draw_explosion_frame(img: &mut RgbaImage, ox: i32, oy: i32, frame: u32) {
    let cx = ox + 16;
    let cy = oy + 16;

    // Frame parameters: (cross_len, cross_width, core_r, alpha_mult)
    let (arm_len, arm_w, core_r, alpha_mult): (i32, i32, i32, f32) = match frame {
        0 => (4, 4, 5, 1.0),
        1 => (8, 5, 6, 1.0),
        2 => (12, 6, 7, 0.9),
        3 => (14, 5, 6, 0.7),
        _ => (15, 4, 5, 0.4),
    };

    // Colors with alpha
    let outer_r = (255.0 * alpha_mult) as u8;
    let outer_g = (100.0 * alpha_mult) as u8;
    let mid_r2 = (255.0 * alpha_mult) as u8;
    let mid_g2 = (180.0 * alpha_mult) as u8;
    let mid_b2 = (40.0 * alpha_mult) as u8;
    let inner_r = 255.min((255.0 * alpha_mult) as u16) as u8;
    let inner_g = 255.min((240.0 * alpha_mult) as u16) as u8;
    let inner_b = 255.min((140.0 * alpha_mult) as u16) as u8;
    let alpha = (255.0 * alpha_mult) as u8;

    let outer = rgba(outer_r, outer_g, 0, alpha);
    let mid = rgba(mid_r2, mid_g2, mid_b2, alpha);
    let inner = rgba(inner_r, inner_g, inner_b, alpha);
    let core_color = rgba(255, 255, 220, alpha);

    let half_w = arm_w / 2;

    // Draw cross arms (outer glow layer)
    // Horizontal arm
    for dx in -arm_len..=arm_len {
        for dy in -(half_w + 1)..=(half_w + 1) {
            let dist = (dx.abs() as f32 / arm_len as f32).max(dy.abs() as f32 / (half_w + 1) as f32);
            if dist <= 1.0 {
                let glow_alpha = ((1.0 - dist) * 0.3 * alpha_mult * 255.0) as u8;
                blend_pixel(img, cx + dx, cy + dy, rgba(255, 80, 0, glow_alpha));
            }
        }
    }
    // Vertical arm
    for dy in -arm_len..=arm_len {
        for dx in -(half_w + 1)..=(half_w + 1) {
            let dist = (dy.abs() as f32 / arm_len as f32).max(dx.abs() as f32 / (half_w + 1) as f32);
            if dist <= 1.0 {
                let glow_alpha = ((1.0 - dist) * 0.3 * alpha_mult * 255.0) as u8;
                blend_pixel(img, cx + dx, cy + dy, rgba(255, 80, 0, glow_alpha));
            }
        }
    }

    // Draw cross arms (main fire)
    // Horizontal
    for dx in -arm_len..=arm_len {
        for dy in -half_w..=half_w {
            let dist_along = dx.abs() as f32 / arm_len as f32;
            let c = if dist_along > 0.7 {
                outer
            } else if dist_along > 0.3 {
                mid
            } else {
                inner
            };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }
    // Vertical
    for dy in -arm_len..=arm_len {
        for dx in -half_w..=half_w {
            let dist_along = dy.abs() as f32 / arm_len as f32;
            let c = if dist_along > 0.7 {
                outer
            } else if dist_along > 0.3 {
                mid
            } else {
                inner
            };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // Center core (brightest)
    blend_circle(img, cx, cy, core_r, inner);
    blend_circle(img, cx, cy, core_r - 2, core_color);
    if frame < 4 {
        // Hot white center
        blend_circle(img, cx, cy, core_r / 2, rgba(255, 255, 255, alpha));
    }
}

// =========================================================================
// Powerups: 11 types in a row, each 32x32
// =========================================================================
fn generate_powerups(out: &Path) {
    let count = 11u32;
    let mut img = RgbaImage::new(TILE * count, TILE);

    for i in 0..count {
        let ox = (i * TILE) as i32;
        fill_rect(&mut img, ox, 0, TILE, TILE, TRANSPARENT);
        draw_powerup_capsule(&mut img, ox, 0);
        draw_powerup_icon(&mut img, ox, 0, i);
    }

    img.save(out.join("powerups.png")).unwrap();
    println!("  powerups.png ({} types)", count);
}

fn draw_powerup_capsule(img: &mut RgbaImage, ox: i32, oy: i32) {
    // White/light capsule container with subtle 3D effect
    let capsule_bg = rgb(235, 235, 240);
    let capsule_hi = rgb(255, 255, 255);
    let capsule_shadow = rgb(190, 190, 200);
    let outline = rgb(60, 60, 70);

    // Outer rounded rectangle (approximated)
    fill_rect(img, ox + 3, oy + 2, 26, 28, outline);
    fill_rect(img, ox + 2, oy + 3, 28, 26, outline);
    // Round corners
    set_pixel(img, ox + 3, oy + 3, outline);
    set_pixel(img, ox + 28, oy + 3, outline);
    set_pixel(img, ox + 3, oy + 28, outline);
    set_pixel(img, ox + 28, oy + 28, outline);

    // Inner fill
    fill_rect(img, ox + 4, oy + 3, 24, 26, capsule_bg);
    fill_rect(img, ox + 3, oy + 4, 26, 24, capsule_bg);

    // Top highlight
    fill_rect(img, ox + 5, oy + 4, 22, 2, capsule_hi);
    fill_rect(img, ox + 4, oy + 5, 1, 2, capsule_hi);

    // Bottom shadow
    fill_rect(img, ox + 5, oy + 27, 22, 1, capsule_shadow);
    fill_rect(img, ox + 27, oy + 24, 1, 3, capsule_shadow);
}

fn draw_powerup_icon(img: &mut RgbaImage, ox: i32, oy: i32, kind: u32) {
    let cx = ox + 16;
    let cy = oy + 16;

    match kind {
        0 => draw_powerup_bombup(img, cx, cy),
        1 => draw_powerup_fireup(img, cx, cy),
        2 => draw_powerup_speedup(img, cx, cy),
        3 => draw_powerup_shield(img, cx, cy),
        4 => draw_powerup_megabomb(img, cx, cy),
        5 => draw_powerup_ghost(img, cx, cy),
        6 => draw_powerup_remotebomb(img, cx, cy),
        7 => draw_powerup_blastpierce(img, cx, cy),
        8 => draw_powerup_bigplayer(img, cx, cy),
        9 => draw_powerup_speedboost(img, cx, cy),
        _ => draw_powerup_extralife(img, cx, cy),
    }
}

fn draw_powerup_bombup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Small bomb with + symbol
    let bomb_c = rgb(35, 35, 42);
    let bomb_hi = rgb(65, 65, 78);

    fill_circle(img, cx - 2, cy + 2, 6, bomb_c);
    fill_circle(img, cx - 2, cy + 2, 5, rgb(45, 45, 55));
    // Highlight
    set_pixel(img, cx - 4, cy, bomb_hi);
    set_pixel(img, cx - 5, cy + 1, bomb_hi);
    // Fuse
    set_pixel(img, cx - 2, cy - 4, rgb(140, 100, 50));
    set_pixel(img, cx - 1, cy - 5, rgb(140, 100, 50));
    set_pixel(img, cx - 1, cy - 6, rgb(255, 200, 50));

    // Plus sign (top-right)
    let plus_c = rgb(255, 80, 80);
    fill_rect(img, cx + 4, cy - 5, 5, 1, plus_c);
    fill_rect(img, cx + 6, cy - 7, 1, 5, plus_c);
}

fn draw_powerup_fireup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Flame icon
    let outer_flame = rgb(230, 70, 20);
    let mid_flame = rgb(255, 160, 30);
    let inner_flame = rgb(255, 240, 100);

    // Outer flame shape
    fill_ellipse(img, cx, cy + 2, 6, 7, outer_flame);
    fill_ellipse(img, cx - 1, cy - 2, 4, 5, outer_flame);
    fill_ellipse(img, cx + 2, cy - 1, 3, 4, outer_flame);

    // Mid flame
    fill_ellipse(img, cx, cy + 2, 4, 5, mid_flame);
    fill_ellipse(img, cx, cy - 1, 3, 4, mid_flame);

    // Inner bright core
    fill_ellipse(img, cx, cy + 3, 2, 3, inner_flame);
    fill_ellipse(img, cx, cy + 1, 1, 2, rgb(255, 255, 180));

    // Tip
    set_pixel(img, cx, cy - 6, outer_flame);
    set_pixel(img, cx, cy - 7, rgb(200, 50, 10));
}

fn draw_powerup_speedup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Boot/shoe icon
    let boot_c = rgb(160, 100, 40);
    let boot_hi = rgb(190, 130, 60);
    let boot_dark = rgb(120, 70, 25);
    let sole = rgb(50, 40, 30);

    // Boot shaft
    fill_rect(img, cx - 3, cy - 7, 5, 8, boot_c);
    fill_rect(img, cx - 3, cy - 7, 5, 1, boot_hi);
    fill_rect(img, cx - 3, cy - 7, 1, 8, boot_hi);

    // Boot toe (pointing right)
    fill_rect(img, cx - 3, cy + 1, 10, 4, boot_c);
    fill_rect(img, cx + 5, cy, 2, 4, boot_c);
    // Toe highlight
    fill_rect(img, cx - 3, cy + 1, 10, 1, boot_hi);

    // Sole
    fill_rect(img, cx - 4, cy + 5, 12, 2, sole);

    // Shadow
    fill_rect(img, cx + 1, cy + 2, 5, 2, boot_dark);

    // Speed lines
    let line_c = rgb(100, 180, 255);
    fill_rect(img, cx - 8, cy - 2, 4, 1, line_c);
    fill_rect(img, cx - 9, cy + 1, 5, 1, line_c);
    fill_rect(img, cx - 7, cy + 4, 3, 1, line_c);
}

fn draw_powerup_shield(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Shield icon
    let shield_outer = rgb(70, 100, 200);
    let shield_mid = rgb(100, 140, 230);
    let shield_inner = rgb(140, 175, 245);
    let shield_hi = rgb(180, 210, 255);

    // Shield shape (wider at top, pointed at bottom)
    for dy in -8i32..=8 {
        let half_w: i32 = if dy < -4 {
            7
        } else if dy < 0 {
            7
        } else if dy < 4 {
            7 - dy
        } else {
            (8 - dy).max(0)
        };
        for dx in -half_w..=half_w {
            let dist = (dx.abs() as f32 / 7.0).max(0.0);
            let c = if dist > 0.7 {
                shield_outer
            } else if dist > 0.4 {
                shield_mid
            } else {
                shield_inner
            };
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // Highlight streak
    for dy in -6..=-2 {
        set_pixel(img, cx - 3, cy + dy, shield_hi);
        set_pixel(img, cx - 2, cy + dy, shield_hi);
    }

    // Center emblem (small star/cross)
    set_pixel(img, cx, cy - 2, shield_hi);
    set_pixel(img, cx - 1, cy - 1, shield_hi);
    set_pixel(img, cx + 1, cy - 1, shield_hi);
    set_pixel(img, cx, cy, shield_hi);
}

fn draw_powerup_megabomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Large bomb with ! symbol
    let bomb_c = rgb(35, 35, 42);

    fill_circle(img, cx, cy + 1, 8, bomb_c);
    fill_circle(img, cx, cy + 1, 7, rgb(50, 50, 60));
    // Highlight
    fill_circle(img, cx - 3, cy - 2, 2, rgb(75, 75, 88));
    // Fuse
    set_pixel(img, cx, cy - 8, rgb(140, 100, 50));
    set_pixel(img, cx + 1, cy - 9, rgb(255, 160, 30));
    set_pixel(img, cx, cy - 9, rgb(255, 200, 50));

    // Exclamation mark
    let exc = rgb(255, 60, 60);
    fill_rect(img, cx - 1, cy - 3, 3, 5, exc);
    fill_rect(img, cx - 1, cy + 4, 3, 2, exc);
}

fn draw_powerup_ghost(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Ghost/phantom shape
    let ghost_c = rgba(220, 220, 230, 200);
    let ghost_hi = rgba(240, 240, 250, 220);

    // Head (rounded top)
    for dy in -8..-2 {
        for dx in -6..=6 {
            let ex = dx as f32 / 6.0;
            let ey = (dy + 8) as f32 / 6.0 - 1.0;
            if ex * ex + ey * ey <= 1.0 {
                blend_pixel(img, cx + dx, cy + dy, ghost_c);
            }
        }
    }
    // Body
    for dy in -2..=6 {
        for dx in -6..=6 {
            blend_pixel(img, cx + dx, cy + dy, ghost_c);
        }
    }
    // Wavy bottom
    for i in 0..4 {
        let bx = cx - 6 + i * 3;
        let extra = if i % 2 == 0 { 0 } else { 2 };
        for dx in 0..3 {
            blend_pixel(img, bx + dx, cy + 7 + extra, ghost_c);
            if extra > 0 {
                blend_pixel(img, bx + dx, cy + 7, ghost_c);
            }
        }
    }

    // Eyes
    fill_rect(img, cx - 4, cy - 3, 3, 3, rgb(20, 20, 30));
    fill_rect(img, cx + 2, cy - 3, 3, 3, rgb(20, 20, 30));
    // Eye gleam
    set_pixel(img, cx - 4, cy - 3, rgb(80, 80, 120));
    set_pixel(img, cx + 2, cy - 3, rgb(80, 80, 120));

    // Highlight on top
    for dx in -3..=0 {
        blend_pixel(img, cx + dx, cy - 7, ghost_hi);
    }
}

fn draw_powerup_remotebomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Bomb with antenna and radio signal
    let bomb_c = rgb(35, 35, 42);

    fill_circle(img, cx, cy + 2, 6, bomb_c);
    fill_circle(img, cx, cy + 2, 5, rgb(50, 50, 58));
    // Highlight
    set_pixel(img, cx - 3, cy, rgb(70, 70, 82));
    set_pixel(img, cx - 2, cy - 1, rgb(70, 70, 82));

    // Antenna (vertical stick)
    fill_rect(img, cx, cy - 7, 1, 5, rgb(180, 180, 185));
    // Antenna top ball
    set_pixel(img, cx - 1, cy - 8, rgb(255, 50, 50));
    set_pixel(img, cx, cy - 8, rgb(255, 50, 50));
    set_pixel(img, cx + 1, cy - 8, rgb(255, 50, 50));
    set_pixel(img, cx, cy - 9, rgb(255, 50, 50));

    // Radio signal arcs
    let signal = rgb(255, 255, 100);
    set_pixel(img, cx + 3, cy - 7, signal);
    set_pixel(img, cx + 4, cy - 8, signal);
    set_pixel(img, cx - 3, cy - 7, signal);
    set_pixel(img, cx - 4, cy - 8, signal);
    // Second arc
    set_pixel(img, cx + 5, cy - 6, rgba(255, 255, 100, 150));
    set_pixel(img, cx - 5, cy - 6, rgba(255, 255, 100, 150));
}

fn draw_powerup_blastpierce(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Arrow piercing through a wall block
    let wall_c = rgb(120, 120, 135);
    let wall_hi = rgb(150, 150, 165);
    let wall_sh = rgb(85, 85, 98);
    let arrow_c = rgb(255, 140, 20);
    let arrow_hi = rgb(255, 200, 80);

    // Small wall block
    fill_rect(img, cx - 4, cy - 4, 8, 8, wall_c);
    fill_rect(img, cx - 4, cy - 4, 8, 1, wall_hi);
    fill_rect(img, cx - 4, cy - 4, 1, 8, wall_hi);
    fill_rect(img, cx - 4, cy + 3, 8, 1, wall_sh);
    fill_rect(img, cx + 3, cy - 4, 1, 8, wall_sh);

    // Arrow going through it (horizontal)
    fill_rect(img, cx - 10, cy - 1, 20, 3, arrow_c);
    fill_rect(img, cx - 10, cy - 1, 20, 1, arrow_hi);

    // Arrow head (right side)
    set_pixel(img, cx + 10, cy - 2, arrow_c);
    set_pixel(img, cx + 10, cy + 2, arrow_c);
    set_pixel(img, cx + 11, cy - 1, arrow_c);
    set_pixel(img, cx + 11, cy + 1, arrow_c);
    set_pixel(img, cx + 11, cy, arrow_c);

    // Crack effect on wall
    set_pixel(img, cx - 2, cy - 3, rgb(80, 80, 90));
    set_pixel(img, cx + 1, cy + 2, rgb(80, 80, 90));
    set_pixel(img, cx - 3, cy + 1, rgb(80, 80, 90));
}

fn draw_powerup_bigplayer(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Upward arrow (grow)
    let arrow_c = rgb(80, 220, 80);
    let arrow_hi = rgb(130, 255, 130);

    // Main shaft
    fill_rect(img, cx - 2, cy - 4, 5, 12, arrow_c);
    fill_rect(img, cx - 2, cy - 4, 5, 1, arrow_hi);
    fill_rect(img, cx - 2, cy - 4, 1, 12, arrow_hi);

    // Arrow head pointing up
    for dy in 0..5 {
        let half_w = 5 - dy;
        fill_rect(img, cx - half_w - 2, cy - 4 - dy, (half_w * 2 + 5) as u32, 1, arrow_c);
    }
    // Arrow head highlight
    for dy in 0..4 {
        let half_w = 4 - dy;
        set_pixel(img, cx - half_w - 2, cy - 5 - dy, arrow_hi);
    }
}

fn draw_powerup_speedboost(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Double lightning bolt
    let bolt_c = rgb(255, 220, 40);
    let bolt_hi = rgb(255, 255, 150);
    let bolt_dark = rgb(220, 170, 20);

    // Left bolt
    let lx = cx - 4;
    draw_lightning_bolt(img, lx, cy - 8, bolt_c, bolt_hi, bolt_dark);

    // Right bolt
    let rx = cx + 3;
    draw_lightning_bolt(img, rx, cy - 8, bolt_c, bolt_hi, bolt_dark);
}

fn draw_lightning_bolt(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>, hi: Rgba<u8>, dark: Rgba<u8>) {
    // Zigzag lightning shape
    // Top segment going down-right
    fill_rect(img, x, y, 4, 2, c);
    fill_rect(img, x, y, 4, 1, hi);
    fill_rect(img, x + 1, y + 2, 3, 2, c);

    // Middle bar going left
    fill_rect(img, x - 2, y + 4, 6, 2, c);
    fill_rect(img, x - 2, y + 4, 6, 1, hi);

    // Bottom segment going down-right
    fill_rect(img, x - 1, y + 6, 3, 2, c);
    fill_rect(img, x, y + 8, 3, 2, c);
    fill_rect(img, x + 1, y + 10, 2, 2, dark);

    // Sharp tip
    set_pixel(img, x + 2, y + 12, dark);
}

fn draw_powerup_extralife(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Heart icon
    let heart_c = rgb(230, 50, 80);
    let heart_hi = rgb(255, 120, 150);
    let heart_dark = rgb(180, 30, 55);

    // Two overlapping circles for top of heart
    fill_circle(img, cx - 3, cy - 3, 4, heart_c);
    fill_circle(img, cx + 3, cy - 3, 4, heart_c);

    // Triangle bottom
    for dy in 0..8 {
        let half_w: i32 = 7 - dy;
        if half_w >= 0 {
            fill_rect(img, cx - half_w, cy + dy, (half_w * 2 + 1) as u32, 1, heart_c);
        }
    }

    // Highlight (top-left of left bump)
    set_pixel(img, cx - 5, cy - 5, heart_hi);
    set_pixel(img, cx - 4, cy - 5, heart_hi);
    set_pixel(img, cx - 5, cy - 4, heart_hi);
    set_pixel(img, cx - 4, cy - 6, heart_hi);

    // Shadow on bottom
    for dy in 5..8 {
        let half_w: i32 = 7 - dy;
        if half_w >= 0 {
            set_pixel(img, cx + half_w, cy + dy, heart_dark);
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
