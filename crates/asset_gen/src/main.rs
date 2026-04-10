use image::{Rgba, RgbaImage};
use std::path::Path;

const TILE: u32 = 32;
const TILE_H: u32 = 48;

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
// Tileset: 3 tiles in a row (ground, wall, brick) each 32x48
// 2.5D 3/4 top-down perspective
// =========================================================================
fn generate_tileset(out: &Path) {
    let mut img = RgbaImage::new(TILE * 3, TILE_H);

    draw_ground_tile(&mut img, 0, 0);
    draw_wall_tile(&mut img, TILE as i32, 0);
    draw_brick_tile(&mut img, (TILE * 2) as i32, 0);

    img.save(out.join("tileset.png")).unwrap();
    println!("  tileset.png (3 tiles 32x48: ground, wall, brick)");
}

/// Ground tile 32x48 — rich green grass with 3/4 perspective.
/// Top ~32px is the main grass area; bottom ~16px has a darker south-edge
/// shadow to suggest the ground plane receding.
fn draw_ground_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    let grass_base = rgb(56, 140, 56);
    let grass_light = rgb(72, 160, 64);
    let grass_dark = rgb(40, 120, 48);
    let grass_accent = rgb(80, 168, 72);
    let dirt_speck = rgb(120, 96, 56);

    for y in 0..TILE_H as i32 {
        for x in 0..TILE as i32 {
            let h = hash_pixel(x as u32, y as u32, 42);
            let variation = (h % 100) as u8;
            let base = if variation < 50 {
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

            // Darken the bottom 16 rows progressively for south-edge depth
            let c = if y >= 32 {
                let factor = ((y - 32) as f32) / 16.0; // 0.0 .. 1.0
                let darken_amt = (factor * 35.0) as u8;
                darken_color(base, darken_amt)
            } else {
                base
            };
            set_pixel(img, ox + x, oy + y, c);
        }
    }

    // Subtle 8x8 grass tufts in the upper region
    for ty in 0..6 {
        for tx in 0..4 {
            let bx = ox + tx * 8;
            let by = oy + ty * 8;
            let seed = (tx * 7 + ty * 13) as u32;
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

    // Very subtle edge lines on south border to ground the tile
    for x in 0..TILE as i32 {
        blend_pixel(img, ox + x, oy + 47, rgba(0, 0, 0, 40));
        blend_pixel(img, ox + x, oy + 46, rgba(0, 0, 0, 15));
    }
}

/// Wall tile 32x48 — indestructible stone/metal block.
/// Top face (upper ~30px): lighter stone viewed from above with cross-hatch/rivets.
/// Front face (lower ~18px): darker south-facing vertical surface with mortar lines.
/// Clear edge line between faces. Light source upper-left.
fn draw_wall_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    let top_face_h: i32 = 30;
    let front_face_h: i32 = 18;

    // --- Top face colors (lighter, viewed from above) ---
    let top_base = rgb(135, 140, 155);
    let top_light = rgb(160, 165, 180);
    let top_highlight = rgb(190, 195, 210);
    let top_rivet = rgb(105, 108, 120);
    let top_rivet_hi = rgb(175, 180, 195);

    // --- Front face colors (darker south-facing wall) ---
    let front_top = rgb(90, 94, 106);     // lighter at top edge
    let _front_base = rgb(72, 75, 86);
    let front_bottom = rgb(52, 54, 64);   // darkest at bottom
    let front_mortar = rgb(60, 62, 72);
    let front_shadow_edge = rgb(40, 42, 50);

    // --- Edge line between faces ---
    let edge_line = rgb(55, 57, 66);
    let edge_highlight = rgb(110, 115, 128);

    // ===== TOP FACE (rows 0..30) =====
    fill_rect(img, ox, oy, TILE, top_face_h as u32, top_base);

    // Top-left highlight strip (light from upper-left)
    fill_rect(img, ox, oy, TILE, 2, top_highlight);
    fill_rect(img, ox, oy, 2, top_face_h as u32, top_highlight);
    // Second-level highlight
    fill_rect(img, ox + 2, oy + 2, TILE - 4, 1, top_light);
    fill_rect(img, ox + 2, oy + 2, 1, (top_face_h - 4) as u32, top_light);

    // Right/bottom edges of top face are slightly darker (shadow side)
    fill_rect(img, ox + 31, oy, 1, top_face_h as u32, rgb(115, 118, 132));
    fill_rect(img, ox + 30, oy, 1, top_face_h as u32, rgb(120, 124, 138));

    // Inner bevel on top face
    fill_rect(img, ox + 4, oy + 4, 24, 22, rgb(125, 130, 145));
    fill_rect(img, ox + 4, oy + 4, 24, 1, rgb(148, 153, 168));
    fill_rect(img, ox + 4, oy + 4, 1, 22, rgb(148, 153, 168));
    fill_rect(img, ox + 4, oy + 25, 24, 1, rgb(105, 108, 120));
    fill_rect(img, ox + 27, oy + 4, 1, 22, rgb(105, 108, 120));

    // Cross-hatch pattern on top face
    for i in 0..5 {
        let px = ox + 8 + i * 4;
        set_pixel(img, px, oy + 8, top_rivet);
        set_pixel(img, ox + 8, oy + 8 + i * 4, top_rivet);
        set_pixel(img, px, oy + 24, top_rivet);
        set_pixel(img, ox + 24, oy + 8 + i * 4, top_rivet);
    }

    // Corner rivets on top face
    let rivet_positions = [(8, 8), (23, 8), (8, 23), (23, 23)];
    for &(rx, ry) in &rivet_positions {
        set_pixel(img, ox + rx, oy + ry, top_rivet);
        set_pixel(img, ox + rx + 1, oy + ry, top_rivet);
        set_pixel(img, ox + rx, oy + ry + 1, top_rivet);
        set_pixel(img, ox + rx + 1, oy + ry + 1, top_rivet);
        // Rivet highlight (upper-left of each rivet)
        set_pixel(img, ox + rx, oy + ry, top_rivet_hi);
    }

    // Center cross detail on top
    fill_rect(img, ox + 14, oy + 10, 4, 12, rgb(115, 118, 132));
    fill_rect(img, ox + 10, oy + 14, 12, 4, rgb(115, 118, 132));
    fill_rect(img, ox + 14, oy + 10, 4, 1, rgb(140, 144, 158));
    fill_rect(img, ox + 10, oy + 14, 1, 4, rgb(140, 144, 158));

    // ===== EDGE LINE (row 30) =====
    fill_rect(img, ox, oy + top_face_h, TILE, 1, edge_line);
    // Highlight on left portion of edge (light from upper-left)
    fill_rect(img, ox, oy + top_face_h - 1, 10, 1, edge_highlight);

    // ===== FRONT FACE (rows 30..48) =====
    for y in 0..front_face_h {
        let t = y as f32 / (front_face_h - 1) as f32; // 0 at top, 1 at bottom
        let row_color = mix_color(front_top, front_bottom, t);
        fill_rect(img, ox, oy + top_face_h + y, TILE, 1, row_color);
    }

    // Horizontal mortar lines on front face (suggesting stone layers)
    for i in 0..3 {
        let my = oy + top_face_h + 4 + i * 5;
        if my < oy + 48 {
            fill_rect(img, ox, my, TILE, 1, front_mortar);
        }
    }

    // Vertical mortar lines (alternating offset per row)
    for row in 0..3 {
        let ry_start = oy + top_face_h + 1 + row * 5;
        let ry_end = (ry_start + 4).min(oy + 48);
        let offset = if row % 2 == 0 { 0 } else { 8 };
        for col in 0..3 {
            let mx = ox + offset + col * 16;
            if mx > ox && mx < ox + 31 {
                for y in ry_start..ry_end {
                    set_pixel(img, mx, y, front_mortar);
                }
            }
        }
    }

    // Left edge highlight on front face (light from upper-left)
    for y in 0..front_face_h {
        let alpha = (60.0 * (1.0 - y as f32 / front_face_h as f32)) as u8;
        blend_pixel(img, ox, oy + top_face_h + y, rgba(200, 200, 220, alpha));
        blend_pixel(img, ox + 1, oy + top_face_h + y, rgba(200, 200, 220, alpha / 2));
    }

    // Bottom shadow edge (darkest)
    fill_rect(img, ox, oy + 47, TILE, 1, front_shadow_edge);
    fill_rect(img, ox, oy + 46, TILE, 1, darken_color(front_bottom, 8));
    // Right edge shadow on front face
    for y in 0..front_face_h {
        blend_pixel(img, ox + 31, oy + top_face_h + y, rgba(0, 0, 0, 40));
        blend_pixel(img, ox + 30, oy + top_face_h + y, rgba(0, 0, 0, 20));
    }
}

/// Brick tile 32x48 — destructible brown brick block.
/// Top face (upper ~30px): brown/tan brick surface from above with brick pattern.
/// Front face (lower ~18px): darker brown side face with horizontal brick layers.
/// Looks more fragile/breakable than the wall.
fn draw_brick_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    let top_face_h: i32 = 30;
    let front_face_h: i32 = 18;

    // --- Top face colors ---
    let top_mortar = rgb(180, 165, 140);
    let brick_base = rgb(195, 125, 70);
    let brick_hi = rgb(218, 155, 95);
    let brick_shadow = rgb(158, 95, 50);
    let brick_dark = rgb(135, 78, 38);

    // --- Front face colors ---
    let front_mortar = rgb(140, 125, 105);
    let front_brick_top = rgb(155, 95, 52);
    let front_brick_bottom = rgb(110, 65, 32);
    let front_brick_hi = rgb(170, 110, 65);
    let front_shadow_edge = rgb(80, 50, 25);

    // --- Edge line ---
    let edge_line = rgb(120, 80, 45);
    let edge_highlight = rgb(170, 120, 72);

    // ===== TOP FACE (rows 0..30) =====
    // Fill with mortar
    fill_rect(img, ox, oy, TILE, top_face_h as u32, top_mortar);

    // Brick layout on top face (viewed from above)
    let brick_w: i32 = 14;
    let brick_h: i32 = 6;
    for row in 0..4 {
        let offset = if row % 2 == 1 { 7 } else { 0 };
        let by = oy + row * (brick_h + 1);
        for col in -1..3 {
            let bx = ox + col * (brick_w + 1) + offset;

            // Clip to top face region
            let draw_h = (brick_h).min((oy + top_face_h) - (by + 1));
            if draw_h <= 0 { continue; }

            // Main brick face
            fill_rect(img, bx + 1, by + 1, brick_w as u32, draw_h as u32, brick_base);
            // Top highlight (1px)
            fill_rect(img, bx + 1, by + 1, brick_w as u32, 1, brick_hi);
            // Left highlight
            fill_rect(img, bx + 1, by + 1, 1, draw_h as u32, brick_hi);
            // Bottom shadow
            if by + brick_h < oy + top_face_h {
                fill_rect(img, bx + 1, by + brick_h, brick_w as u32, 1, brick_shadow);
            }
            // Right shadow
            fill_rect(img, bx + brick_w, by + 1, 1, draw_h as u32, brick_shadow);

            // Inner texture variation (cracks)
            let seed = (row * 5 + col + 3) as u32;
            if hash_pixel(col as u32, row as u32, seed) % 3 == 0 {
                let cx = bx + 3 + (hash_pixel(row as u32, col as u32, 55) % 8) as i32;
                let cy = by + 2 + (hash_pixel(col as u32, row as u32, 66) % 3) as i32;
                if cy < oy + top_face_h {
                    set_pixel(img, cx, cy, brick_dark);
                    set_pixel(img, cx + 1, cy, brick_shadow);
                }
            }
        }
    }

    // Top-left highlight on top face (light from upper-left)
    fill_rect(img, ox, oy, TILE, 1, lighten_color(top_mortar, 30));
    fill_rect(img, ox, oy, 1, top_face_h as u32, lighten_color(top_mortar, 25));
    // Right edge subtle shadow
    fill_rect(img, ox + 31, oy, 1, top_face_h as u32, darken_color(top_mortar, 20));

    // ===== EDGE LINE (row 30) =====
    fill_rect(img, ox, oy + top_face_h, TILE, 1, edge_line);
    // Highlight on left portion
    fill_rect(img, ox, oy + top_face_h - 1, 8, 1, edge_highlight);

    // ===== FRONT FACE (rows 30..48) =====
    // Gradient fill from lighter top to darker bottom
    for y in 0..front_face_h {
        let t = y as f32 / (front_face_h - 1) as f32;
        let row_color = mix_color(front_brick_top, front_brick_bottom, t);
        fill_rect(img, ox, oy + top_face_h + y, TILE, 1, row_color);
    }

    // Horizontal mortar lines on front face
    let front_brick_rows: i32 = 3;
    let front_row_h: i32 = front_face_h / front_brick_rows;
    for i in 1..front_brick_rows {
        let my = oy + top_face_h + i * front_row_h;
        fill_rect(img, ox, my, TILE, 1, front_mortar);
    }

    // Vertical mortar lines on front face (different offset per row for brick pattern)
    for row in 0..front_brick_rows {
        let ry_start = oy + top_face_h + row * front_row_h + 1;
        let ry_end = (ry_start + front_row_h - 1).min(oy + 48);
        let offset = if row % 2 == 0 { 0 } else { 8 };
        for col in 0..3 {
            let mx = ox + offset + col * 11;
            if mx > ox && mx < ox + 31 {
                for y in ry_start..ry_end {
                    set_pixel(img, mx, y, front_mortar);
                }
            }
        }
    }

    // Individual brick highlight on front face (top edge of each brick is slightly brighter)
    for row in 0..front_brick_rows {
        let hy = oy + top_face_h + row * front_row_h + 1;
        if hy < oy + 48 {
            fill_rect(img, ox + 1, hy, 30, 1, front_brick_hi);
        }
    }

    // Left edge highlight on front face
    for y in 0..front_face_h {
        let alpha = (50.0 * (1.0 - y as f32 / front_face_h as f32)) as u8;
        blend_pixel(img, ox, oy + top_face_h + y, rgba(220, 180, 140, alpha));
        blend_pixel(img, ox + 1, oy + top_face_h + y, rgba(220, 180, 140, alpha / 2));
    }

    // Bottom shadow edge (darkest)
    fill_rect(img, ox, oy + 47, TILE, 1, front_shadow_edge);
    fill_rect(img, ox, oy + 46, TILE, 1, darken_color(front_brick_bottom, 12));
    // Right edge shadow
    for y in 0..front_face_h {
        blend_pixel(img, ox + 31, oy + top_face_h + y, rgba(0, 0, 0, 40));
        blend_pixel(img, ox + 30, oy + top_face_h + y, rgba(0, 0, 0, 18));
    }

    // Small cracks on front face for "fragile" look
    for i in 0..3u32 {
        let cx = ox + 5 + (hash_pixel(i, 0, 123) % 20) as i32;
        let cy = oy + top_face_h + 3 + (hash_pixel(i, 1, 456) % 12) as i32;
        if cy < oy + 47 {
            set_pixel(img, cx, cy, darken_color(front_brick_bottom, 20));
            set_pixel(img, cx + 1, cy + 1, darken_color(front_brick_bottom, 15));
        }
    }
}

// =========================================================================
// Players: 4 colors x 4 directions x 3 frames  (384 x 128, 32x32 per frame)
// 3/4 top-down perspective: visible head top, compressed body, elliptical shadow
// =========================================================================
fn generate_players(out: &Path) {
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
                fill_rect(&mut img, ox, oy, TILE, TILE, TRANSPARENT);
                draw_bomberman(&mut img, ox, oy, dir, frame, accent, accent_dark);
            }
        }
    }

    img.save(out.join("players.png")).unwrap();
    println!("  players.png (4 colors x 4 dirs x 3 frames)");
}

/// Draw a single Bomberman character in 3/4 top-down perspective.
/// Key differences from flat view:
/// - Visible top/crown of the head (circular cap area)
/// - Body compressed vertically (viewed from above)
/// - Elliptical shadow on the ground beneath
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
    let head_top_color = rgb(225, 225, 230); // visible crown of head (slightly off-white)
    let head_top_hi = rgb(248, 248, 255);

    // Body bob for walk animation
    let body_bob: i32 = match frame {
        1 => -1,
        _ => 0,
    };

    let cx = ox + 16;

    // --- Elliptical ground shadow at bottom ---
    blend_ellipse(img, cx, oy + 29, 7, 2, rgba(0, 0, 0, 50));

    let head_cy = oy + 11 + body_bob;
    let body_top = oy + 18 + body_bob;

    // --- Antenna ---
    let ant_x = cx;
    let ant_top = oy + 2 + body_bob;
    set_pixel(img, ant_x, ant_top, accent);
    set_pixel(img, ant_x, ant_top + 1, accent);
    set_pixel(img, ant_x, ant_top + 2, accent_dark);
    set_pixel(img, ant_x - 1, ant_top, accent);
    set_pixel(img, ant_x + 1, ant_top, accent);

    // --- Head (viewed from 3/4 above) ---
    // Main head sphere
    fill_ellipse(img, cx, head_cy, 7, 6, white);

    // Visible TOP of head (circular crown cap) — the key 3/4 element
    // Draw a smaller ellipse at the upper part of the head
    fill_ellipse(img, cx, head_cy - 2, 5, 3, head_top_color);
    // Crown highlight (top-left, light from upper-left)
    set_pixel(img, cx - 2, head_cy - 4, head_top_hi);
    set_pixel(img, cx - 1, head_cy - 4, head_top_hi);
    set_pixel(img, cx - 3, head_cy - 3, head_top_hi);

    // Head bottom shading (viewed from above, bottom of head is shadowed)
    for dx in -6..=6 {
        for dy in 3..=6 {
            let ex = (dx as f32) / 7.0;
            let ey = (dy as f32) / 6.0;
            if ex * ex + ey * ey <= 1.0 {
                blend_pixel(img, cx + dx, head_cy + dy, rgba(0, 0, 0, 30));
            }
        }
    }

    // --- Face details based on direction ---
    match dir {
        0 => {
            // DOWN (front) — full face visible, you see head top + face
            // Eyes (placed lower since we see from above)
            fill_rect(img, cx - 4, head_cy, 2, 3, eye_white);
            fill_rect(img, cx + 3, head_cy, 2, 3, eye_white);
            // Pupils
            set_pixel(img, cx - 3, head_cy + 1, black);
            set_pixel(img, cx - 3, head_cy + 2, black);
            set_pixel(img, cx + 3, head_cy + 1, black);
            set_pixel(img, cx + 3, head_cy + 2, black);
            // Mouth
            set_pixel(img, cx - 1, head_cy + 4, rgb(180, 100, 80));
            set_pixel(img, cx, head_cy + 4, rgb(180, 100, 80));
            set_pixel(img, cx + 1, head_cy + 4, rgb(180, 100, 80));
        }
        1 => {
            // UP (back) — back of head, top clearly visible
            // More prominent head top
            fill_ellipse(img, cx, head_cy - 2, 6, 4, head_top_color);
            fill_ellipse(img, cx - 1, head_cy - 3, 4, 2, head_top_hi);
            // Colored band on back
            fill_rect(img, cx - 4, head_cy + 2, 9, 2, accent);
        }
        2 => {
            // LEFT — profile with visible head top
            // One eye on left side
            fill_rect(img, cx - 4, head_cy, 2, 3, eye_white);
            set_pixel(img, cx - 4, head_cy + 1, black);
            set_pixel(img, cx - 4, head_cy + 2, black);
            // Mouth
            set_pixel(img, cx - 5, head_cy + 4, rgb(180, 100, 80));
            set_pixel(img, cx - 4, head_cy + 4, rgb(180, 100, 80));
            // Head top visible (offset for profile)
            fill_ellipse(img, cx - 1, head_cy - 2, 5, 3, head_top_color);
        }
        _ => {
            // RIGHT — profile with visible head top
            fill_rect(img, cx + 3, head_cy, 2, 3, eye_white);
            set_pixel(img, cx + 4, head_cy + 1, black);
            set_pixel(img, cx + 4, head_cy + 2, black);
            // Mouth
            set_pixel(img, cx + 4, head_cy + 4, rgb(180, 100, 80));
            set_pixel(img, cx + 5, head_cy + 4, rgb(180, 100, 80));
            // Head top visible (offset for profile)
            fill_ellipse(img, cx + 1, head_cy - 2, 5, 3, head_top_color);
        }
    }

    // --- Body (compressed vertically — seen from above, shoulders visible) ---
    // Shoulders (wider, seen from above)
    fill_rect(img, cx - 6, body_top, 13, 2, white);
    fill_rect(img, cx - 6, body_top, 13, 1, white_shade);
    // Torso (narrower below shoulders)
    fill_rect(img, cx - 5, body_top + 2, 11, 4, white);
    // Torso shading
    fill_rect(img, cx - 5, body_top + 4, 1, 2, white_shadow);
    fill_rect(img, cx + 5, body_top + 4, 1, 2, white_shadow);

    // Accent belt
    fill_rect(img, cx - 5, body_top + 4, 11, 2, accent);
    fill_rect(img, cx - 5, body_top + 5, 11, 1, accent_dark);

    // Arms (small stubs visible from above)
    match dir {
        2 => {
            fill_rect(img, cx - 8, body_top + 1, 2, 3, white);
            set_pixel(img, cx - 8, body_top + 3, skin);
            set_pixel(img, cx - 7, body_top + 3, skin);
        }
        3 => {
            fill_rect(img, cx + 7, body_top + 1, 2, 3, white);
            set_pixel(img, cx + 7, body_top + 3, skin);
            set_pixel(img, cx + 8, body_top + 3, skin);
        }
        _ => {
            // Both arms visible
            fill_rect(img, cx - 8, body_top + 1, 2, 3, white);
            set_pixel(img, cx - 8, body_top + 3, skin);
            set_pixel(img, cx - 7, body_top + 3, skin);
            fill_rect(img, cx + 7, body_top + 1, 2, 3, white);
            set_pixel(img, cx + 7, body_top + 3, skin);
            set_pixel(img, cx + 8, body_top + 3, skin);
        }
    }

    // --- Legs with walk animation (compressed, seen from above) ---
    let leg_y = body_top + 6;
    let leg_offset: i32 = match frame {
        0 => 0,
        1 => 2,
        _ => -2,
    };

    // Left leg (shorter due to perspective)
    fill_rect(img, cx - 4 + leg_offset, leg_y, 3, 3, white);
    fill_rect(img, cx - 4 + leg_offset, leg_y + 2, 3, 1, accent_dark);
    // Right leg
    fill_rect(img, cx + 2 - leg_offset, leg_y, 3, 3, white);
    fill_rect(img, cx + 2 - leg_offset, leg_y + 2, 3, 1, accent_dark);

    // Shoes (smaller, viewed from above)
    let shoe_y = leg_y + 3;
    fill_rect(img, cx - 5 + leg_offset, shoe_y, 4, 1, shoe);
    set_pixel(img, cx - 5 + leg_offset, shoe_y, shoe_hi);
    fill_rect(img, cx + 1 - leg_offset, shoe_y, 4, 1, shoe);
    set_pixel(img, cx + 1 - leg_offset, shoe_y, shoe_hi);
}

// =========================================================================
// Bomb: 3 animation frames (pulse) — 96x32 (3 frames of 32x32)
// 3/4 top-down: visible top surface, elliptical ground shadow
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
    let bomb_top = rgb(60, 60, 72);  // lighter top surface
    let bomb_top_hi = rgb(90, 90, 105);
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

    // Elliptical ground shadow (3/4 perspective)
    blend_ellipse(img, cx, cy + r + 1, r, 3, rgba(0, 0, 0, 55));

    // Main bomb body (slightly flattened vertically for 3/4 view)
    fill_ellipse(img, cx, cy, r, r - 1, bomb_black);
    fill_ellipse(img, cx, cy, r - 1, r - 2, bomb_body);

    // Visible top surface of the bomb (circular highlight area on top)
    fill_ellipse(img, cx, cy - 2, r - 3, r - 5, bomb_top);
    // Top surface highlight
    fill_ellipse(img, cx - 1, cy - 3, r - 5, r - 7, bomb_top_hi);

    // Cross-shaped ridges
    fill_rect(img, cx - r + 2, cy - 1, (2 * r - 3) as u32, 2, bomb_ridge);
    fill_rect(img, cx - 1, cy - r + 3, 2, (2 * r - 5) as u32, bomb_ridge);

    // Specular highlight (top-left, more prominent for 3/4 view)
    fill_circle(img, cx - 3, cy - 3, 2, bomb_hi);
    set_pixel(img, cx - 4, cy - 4, rgb(110, 110, 125));
    set_pixel(img, cx - 2, cy - 5, rgb(100, 100, 115));
    set_pixel(img, cx - 5, cy - 3, rgb(95, 95, 108));

    // Fuse on top
    let fuse_base_y = cy - r + 1;
    set_pixel(img, cx, fuse_base_y, fuse_color);
    set_pixel(img, cx, fuse_base_y - 1, fuse_color);
    set_pixel(img, cx + 1, fuse_base_y - 2, fuse_color);
    set_pixel(img, cx + 1, fuse_base_y - 3, fuse_dark);
    set_pixel(img, cx + 2, fuse_base_y - 3, fuse_dark);

    // Spark at tip — animated per frame
    let spark_x = cx + 2;
    let spark_y = fuse_base_y - 4;
    match frame {
        0 => {
            set_pixel(img, spark_x, spark_y, rgb(255, 230, 50));
            set_pixel(img, spark_x + 1, spark_y, rgb(255, 200, 30));
            set_pixel(img, spark_x, spark_y - 1, rgb(255, 255, 120));
            set_pixel(img, spark_x - 1, spark_y, rgb(255, 180, 20));
        }
        1 => {
            set_pixel(img, spark_x, spark_y, rgb(255, 160, 30));
            set_pixel(img, spark_x - 1, spark_y - 1, rgb(255, 200, 50));
            set_pixel(img, spark_x + 1, spark_y - 1, rgb(255, 140, 20));
            set_pixel(img, spark_x, spark_y - 1, rgb(255, 120, 10));
        }
        _ => {
            set_pixel(img, spark_x, spark_y, rgb(255, 255, 200));
            set_pixel(img, spark_x + 1, spark_y, rgb(255, 240, 150));
            set_pixel(img, spark_x, spark_y - 1, rgb(255, 255, 255));
            set_pixel(img, spark_x - 1, spark_y - 1, rgb(255, 220, 100));
            set_pixel(img, spark_x + 1, spark_y - 1, rgb(255, 200, 80));
        }
    }
}

// =========================================================================
// Explosion: 5 frames — 160x32 (5 frames of 32x32)
// Cross-shaped with 3/4 perspective: spreads on ground with slight upward component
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

    // 3/4 perspective: vertical arm is slightly compressed/shifted down
    let v_compress: f32 = 0.85;  // vertical arms are shorter
    let v_arm_len = (arm_len as f32 * v_compress) as i32;

    // Ground glow (elliptical, suggesting fire spreading on the ground)
    let glow_alpha = (40.0 * alpha_mult) as u8;
    blend_ellipse(img, cx, cy + 2, arm_len, v_arm_len / 2, rgba(255, 100, 0, glow_alpha));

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

    // Horizontal arm outer glow
    for dx in -arm_len..=arm_len {
        for dy in -(half_w + 1)..=(half_w + 1) {
            let dist = (dx.abs() as f32 / arm_len as f32).max(dy.abs() as f32 / (half_w + 1) as f32);
            if dist <= 1.0 {
                let glow_a = ((1.0 - dist) * 0.3 * alpha_mult * 255.0) as u8;
                blend_pixel(img, cx + dx, cy + dy, rgba(255, 80, 0, glow_a));
            }
        }
    }
    // Vertical arm outer glow (compressed)
    for dy in -v_arm_len..=v_arm_len {
        for dx in -(half_w + 1)..=(half_w + 1) {
            let dist = (dy.abs() as f32 / v_arm_len as f32).max(dx.abs() as f32 / (half_w + 1) as f32);
            if dist <= 1.0 {
                let glow_a = ((1.0 - dist) * 0.3 * alpha_mult * 255.0) as u8;
                // Shift slightly down for 3/4 ground feel
                blend_pixel(img, cx + dx, cy + dy + 1, rgba(255, 80, 0, glow_a));
            }
        }
    }

    // Horizontal arm main fire
    for dx in -arm_len..=arm_len {
        for dy in -half_w..=half_w {
            let dist_along = dx.abs() as f32 / arm_len as f32;
            let c = if dist_along > 0.7 { outer } else if dist_along > 0.3 { mid } else { inner };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }
    // Vertical arm main fire (compressed + shifted)
    for dy in -v_arm_len..=v_arm_len {
        for dx in -half_w..=half_w {
            let dist_along = dy.abs() as f32 / v_arm_len as f32;
            let c = if dist_along > 0.7 { outer } else if dist_along > 0.3 { mid } else { inner };
            blend_pixel(img, cx + dx, cy + dy + 1, c);
        }
    }

    // Upward component: a small bright column rising from center (3/4 perspective)
    if frame < 4 {
        let up_height = (core_r as f32 * 0.8) as i32;
        let up_alpha = (180.0 * alpha_mult) as u8;
        for dy in 1..=up_height {
            let fade = 1.0 - (dy as f32 / up_height as f32);
            let a = (up_alpha as f32 * fade) as u8;
            blend_pixel(img, cx - 1, cy - half_w - dy, rgba(255, 200, 60, a));
            blend_pixel(img, cx, cy - half_w - dy, rgba(255, 220, 80, a));
            blend_pixel(img, cx + 1, cy - half_w - dy, rgba(255, 200, 60, a));
        }
    }

    // Center core
    blend_circle(img, cx, cy, core_r, inner);
    blend_circle(img, cx, cy, core_r - 2, core_color);
    if frame < 4 {
        blend_circle(img, cx, cy, core_r / 2, rgba(255, 255, 255, alpha));
    }
}

// =========================================================================
// Powerups: 11 types in a row — 352x32 (each 32x32)
// 3/4 perspective: capsule/box with visible top + front face, ground shadow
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

/// Powerup capsule with 2.5D box effect: visible top face + front face + ground shadow
fn draw_powerup_capsule(img: &mut RgbaImage, ox: i32, oy: i32) {
    let outline = rgb(55, 55, 65);
    // Top face colors
    let top_bg = rgb(240, 240, 248);
    let top_hi = rgb(255, 255, 255);
    // Front face colors
    let front_top_c = rgb(210, 210, 220);
    let front_bot_c = rgb(180, 180, 195);
    let front_shadow = rgb(155, 155, 170);

    let box_top: i32 = 3;       // y start of top face
    let top_h: i32 = 16;        // height of top face
    let front_h: i32 = 8;       // height of front face
    let edge_y = box_top + top_h; // y of edge between top and front

    // Ground shadow
    blend_ellipse(img, ox + 16, oy + 29, 10, 2, rgba(0, 0, 0, 35));

    // Outline: top face
    fill_rect(img, ox + 3, oy + box_top, 26, (top_h + front_h) as u32, outline);
    fill_rect(img, ox + 2, oy + box_top + 1, 28, (top_h + front_h - 2) as u32, outline);

    // Top face fill
    fill_rect(img, ox + 4, oy + box_top + 1, 24, (top_h - 1) as u32, top_bg);
    fill_rect(img, ox + 3, oy + box_top + 2, 26, (top_h - 3) as u32, top_bg);

    // Top face highlight (upper-left)
    fill_rect(img, ox + 5, oy + box_top + 2, 20, 2, top_hi);
    fill_rect(img, ox + 4, oy + box_top + 3, 1, 4, top_hi);

    // Edge line
    fill_rect(img, ox + 3, oy + edge_y, 26, 1, outline);

    // Front face fill (gradient)
    for y in 0..front_h {
        let t = y as f32 / (front_h - 1).max(1) as f32;
        let c = mix_color(front_top_c, front_bot_c, t);
        fill_rect(img, ox + 4, oy + edge_y + 1 + y, 24, 1, c);
        // Narrower at edges
        if y > 0 {
            set_pixel(img, ox + 3, oy + edge_y + 1 + y, c);
        }
    }

    // Front face bottom shadow
    fill_rect(img, ox + 4, oy + edge_y + front_h - 1, 24, 1, front_shadow);

    // Left highlight on front face
    for y in 0..front_h - 1 {
        blend_pixel(img, ox + 4, oy + edge_y + 1 + y, rgba(255, 255, 255, 30));
    }
    // Right shadow on front face
    for y in 0..front_h - 1 {
        blend_pixel(img, ox + 27, oy + edge_y + 1 + y, rgba(0, 0, 0, 25));
    }
}

fn draw_powerup_icon(img: &mut RgbaImage, ox: i32, oy: i32, kind: u32) {
    let cx = ox + 16;
    let cy = oy + 13; // icons centered in the top face area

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
    let bomb_c = rgb(35, 35, 42);
    let bomb_hi = rgb(65, 65, 78);

    fill_circle(img, cx - 2, cy + 1, 5, bomb_c);
    fill_circle(img, cx - 2, cy + 1, 4, rgb(45, 45, 55));
    set_pixel(img, cx - 4, cy - 1, bomb_hi);
    set_pixel(img, cx - 5, cy, bomb_hi);
    // Fuse
    set_pixel(img, cx - 2, cy - 4, rgb(140, 100, 50));
    set_pixel(img, cx - 1, cy - 5, rgb(140, 100, 50));
    set_pixel(img, cx - 1, cy - 6, rgb(255, 200, 50));

    // Plus sign
    let plus_c = rgb(255, 80, 80);
    fill_rect(img, cx + 3, cy - 4, 5, 1, plus_c);
    fill_rect(img, cx + 5, cy - 6, 1, 5, plus_c);
}

fn draw_powerup_fireup(img: &mut RgbaImage, cx: i32, cy: i32) {
    let outer_flame = rgb(230, 70, 20);
    let mid_flame = rgb(255, 160, 30);
    let inner_flame = rgb(255, 240, 100);

    fill_ellipse(img, cx, cy + 1, 5, 6, outer_flame);
    fill_ellipse(img, cx - 1, cy - 2, 3, 4, outer_flame);
    fill_ellipse(img, cx + 2, cy - 1, 2, 3, outer_flame);

    fill_ellipse(img, cx, cy + 1, 3, 4, mid_flame);
    fill_ellipse(img, cx, cy - 1, 2, 3, mid_flame);

    fill_ellipse(img, cx, cy + 2, 2, 2, inner_flame);
    fill_ellipse(img, cx, cy, 1, 2, rgb(255, 255, 180));

    set_pixel(img, cx, cy - 6, outer_flame);
    set_pixel(img, cx, cy - 7, rgb(200, 50, 10));
}

fn draw_powerup_speedup(img: &mut RgbaImage, cx: i32, cy: i32) {
    let boot_c = rgb(160, 100, 40);
    let boot_hi = rgb(190, 130, 60);
    let boot_dark = rgb(120, 70, 25);
    let sole = rgb(50, 40, 30);

    fill_rect(img, cx - 3, cy - 6, 5, 7, boot_c);
    fill_rect(img, cx - 3, cy - 6, 5, 1, boot_hi);
    fill_rect(img, cx - 3, cy - 6, 1, 7, boot_hi);

    fill_rect(img, cx - 3, cy + 1, 9, 3, boot_c);
    fill_rect(img, cx + 4, cy, 2, 3, boot_c);
    fill_rect(img, cx - 3, cy + 1, 9, 1, boot_hi);

    fill_rect(img, cx - 4, cy + 4, 11, 2, sole);
    fill_rect(img, cx + 1, cy + 2, 4, 1, boot_dark);

    let line_c = rgb(100, 180, 255);
    fill_rect(img, cx - 8, cy - 2, 4, 1, line_c);
    fill_rect(img, cx - 9, cy + 1, 5, 1, line_c);
    fill_rect(img, cx - 7, cy + 4, 3, 1, line_c);
}

fn draw_powerup_shield(img: &mut RgbaImage, cx: i32, cy: i32) {
    let shield_outer = rgb(70, 100, 200);
    let shield_mid = rgb(100, 140, 230);
    let shield_inner = rgb(140, 175, 245);
    let shield_hi = rgb(180, 210, 255);

    for dy in -7i32..=7 {
        let half_w: i32 = if dy < -3 {
            6
        } else if dy < 0 {
            6
        } else if dy < 3 {
            6 - dy
        } else {
            (7 - dy).max(0)
        };
        for dx in -half_w..=half_w {
            let dist = (dx.abs() as f32 / 6.0).max(0.0);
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

    for dy in -5..=-1 {
        set_pixel(img, cx - 3, cy + dy, shield_hi);
        set_pixel(img, cx - 2, cy + dy, shield_hi);
    }

    set_pixel(img, cx, cy - 2, shield_hi);
    set_pixel(img, cx - 1, cy - 1, shield_hi);
    set_pixel(img, cx + 1, cy - 1, shield_hi);
    set_pixel(img, cx, cy, shield_hi);
}

fn draw_powerup_megabomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    let bomb_c = rgb(35, 35, 42);

    fill_circle(img, cx, cy, 7, bomb_c);
    fill_circle(img, cx, cy, 6, rgb(50, 50, 60));
    fill_circle(img, cx - 2, cy - 2, 2, rgb(75, 75, 88));
    set_pixel(img, cx, cy - 7, rgb(140, 100, 50));
    set_pixel(img, cx + 1, cy - 8, rgb(255, 160, 30));
    set_pixel(img, cx, cy - 8, rgb(255, 200, 50));

    let exc = rgb(255, 60, 60);
    fill_rect(img, cx - 1, cy - 3, 3, 5, exc);
    fill_rect(img, cx - 1, cy + 3, 3, 2, exc);
}

fn draw_powerup_ghost(img: &mut RgbaImage, cx: i32, cy: i32) {
    let ghost_c = rgba(220, 220, 230, 200);
    let ghost_hi = rgba(240, 240, 250, 220);

    for dy in -7..-2 {
        for dx in -5..=5 {
            let ex = dx as f32 / 5.0;
            let ey = (dy + 7) as f32 / 5.0 - 1.0;
            if ex * ex + ey * ey <= 1.0 {
                blend_pixel(img, cx + dx, cy + dy, ghost_c);
            }
        }
    }
    for dy in -2..=5 {
        for dx in -5..=5 {
            blend_pixel(img, cx + dx, cy + dy, ghost_c);
        }
    }
    for i in 0..4 {
        let bx = cx - 5 + i * 3;
        let extra = if i % 2 == 0 { 0 } else { 2 };
        for dx in 0..3 {
            blend_pixel(img, bx + dx, cy + 6 + extra, ghost_c);
            if extra > 0 {
                blend_pixel(img, bx + dx, cy + 6, ghost_c);
            }
        }
    }

    fill_rect(img, cx - 3, cy - 3, 2, 2, rgb(20, 20, 30));
    fill_rect(img, cx + 2, cy - 3, 2, 2, rgb(20, 20, 30));
    set_pixel(img, cx - 3, cy - 3, rgb(80, 80, 120));
    set_pixel(img, cx + 2, cy - 3, rgb(80, 80, 120));

    for dx in -2..=0 {
        blend_pixel(img, cx + dx, cy - 6, ghost_hi);
    }
}

fn draw_powerup_remotebomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    let bomb_c = rgb(35, 35, 42);

    fill_circle(img, cx, cy + 1, 5, bomb_c);
    fill_circle(img, cx, cy + 1, 4, rgb(50, 50, 58));
    set_pixel(img, cx - 3, cy - 1, rgb(70, 70, 82));
    set_pixel(img, cx - 2, cy - 2, rgb(70, 70, 82));

    fill_rect(img, cx, cy - 6, 1, 4, rgb(180, 180, 185));
    set_pixel(img, cx - 1, cy - 7, rgb(255, 50, 50));
    set_pixel(img, cx, cy - 7, rgb(255, 50, 50));
    set_pixel(img, cx + 1, cy - 7, rgb(255, 50, 50));
    set_pixel(img, cx, cy - 8, rgb(255, 50, 50));

    let signal = rgb(255, 255, 100);
    set_pixel(img, cx + 3, cy - 6, signal);
    set_pixel(img, cx + 4, cy - 7, signal);
    set_pixel(img, cx - 3, cy - 6, signal);
    set_pixel(img, cx - 4, cy - 7, signal);
    set_pixel(img, cx + 5, cy - 5, rgba(255, 255, 100, 150));
    set_pixel(img, cx - 5, cy - 5, rgba(255, 255, 100, 150));
}

fn draw_powerup_blastpierce(img: &mut RgbaImage, cx: i32, cy: i32) {
    let wall_c = rgb(120, 120, 135);
    let wall_hi = rgb(150, 150, 165);
    let wall_sh = rgb(85, 85, 98);
    let arrow_c = rgb(255, 140, 20);
    let arrow_hi = rgb(255, 200, 80);

    fill_rect(img, cx - 3, cy - 3, 7, 7, wall_c);
    fill_rect(img, cx - 3, cy - 3, 7, 1, wall_hi);
    fill_rect(img, cx - 3, cy - 3, 1, 7, wall_hi);
    fill_rect(img, cx - 3, cy + 3, 7, 1, wall_sh);
    fill_rect(img, cx + 3, cy - 3, 1, 7, wall_sh);

    fill_rect(img, cx - 9, cy - 1, 18, 3, arrow_c);
    fill_rect(img, cx - 9, cy - 1, 18, 1, arrow_hi);

    set_pixel(img, cx + 9, cy - 2, arrow_c);
    set_pixel(img, cx + 9, cy + 2, arrow_c);
    set_pixel(img, cx + 10, cy - 1, arrow_c);
    set_pixel(img, cx + 10, cy + 1, arrow_c);
    set_pixel(img, cx + 10, cy, arrow_c);

    set_pixel(img, cx - 1, cy - 2, rgb(80, 80, 90));
    set_pixel(img, cx + 1, cy + 2, rgb(80, 80, 90));
    set_pixel(img, cx - 2, cy + 1, rgb(80, 80, 90));
}

fn draw_powerup_bigplayer(img: &mut RgbaImage, cx: i32, cy: i32) {
    let arrow_c = rgb(80, 220, 80);
    let arrow_hi = rgb(130, 255, 130);

    fill_rect(img, cx - 2, cy - 3, 5, 10, arrow_c);
    fill_rect(img, cx - 2, cy - 3, 5, 1, arrow_hi);
    fill_rect(img, cx - 2, cy - 3, 1, 10, arrow_hi);

    for dy in 0..5 {
        let half_w = 5 - dy;
        fill_rect(img, cx - half_w - 2, cy - 3 - dy, (half_w * 2 + 5) as u32, 1, arrow_c);
    }
    for dy in 0..4 {
        let half_w = 4 - dy;
        set_pixel(img, cx - half_w - 2, cy - 4 - dy, arrow_hi);
    }
}

fn draw_powerup_speedboost(img: &mut RgbaImage, cx: i32, cy: i32) {
    let bolt_c = rgb(255, 220, 40);
    let bolt_hi = rgb(255, 255, 150);
    let bolt_dark = rgb(220, 170, 20);

    let lx = cx - 4;
    draw_lightning_bolt(img, lx, cy - 7, bolt_c, bolt_hi, bolt_dark);
    let rx = cx + 3;
    draw_lightning_bolt(img, rx, cy - 7, bolt_c, bolt_hi, bolt_dark);
}

fn draw_lightning_bolt(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>, hi: Rgba<u8>, dark: Rgba<u8>) {
    fill_rect(img, x, y, 4, 2, c);
    fill_rect(img, x, y, 4, 1, hi);
    fill_rect(img, x + 1, y + 2, 3, 2, c);

    fill_rect(img, x - 2, y + 4, 6, 2, c);
    fill_rect(img, x - 2, y + 4, 6, 1, hi);

    fill_rect(img, x - 1, y + 6, 3, 2, c);
    fill_rect(img, x, y + 8, 3, 2, c);
    fill_rect(img, x + 1, y + 10, 2, 2, dark);

    set_pixel(img, x + 2, y + 12, dark);
}

fn draw_powerup_extralife(img: &mut RgbaImage, cx: i32, cy: i32) {
    let heart_c = rgb(230, 50, 80);
    let heart_hi = rgb(255, 120, 150);
    let heart_dark = rgb(180, 30, 55);

    fill_circle(img, cx - 3, cy - 2, 4, heart_c);
    fill_circle(img, cx + 3, cy - 2, 4, heart_c);

    for dy in 0..7 {
        let half_w: i32 = 6 - dy;
        if half_w >= 0 {
            fill_rect(img, cx - half_w, cy + dy, (half_w * 2 + 1) as u32, 1, heart_c);
        }
    }

    set_pixel(img, cx - 5, cy - 4, heart_hi);
    set_pixel(img, cx - 4, cy - 4, heart_hi);
    set_pixel(img, cx - 5, cy - 3, heart_hi);
    set_pixel(img, cx - 4, cy - 5, heart_hi);

    for dy in 4..7 {
        let half_w: i32 = 6 - dy;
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
