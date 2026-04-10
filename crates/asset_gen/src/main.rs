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
const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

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
    if rx <= 0 || ry <= 0 { return; }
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
    if rx <= 0 || ry <= 0 { return; }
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
// New volumetric drawing helpers
// =========================================================================

/// Draw an outlined circle: black outline first, then fill
fn draw_outlined_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, fill_c: Rgba<u8>) {
    fill_circle(img, cx, cy, r + 1, BLACK);
    fill_circle(img, cx, cy, r, fill_c);
}

/// Draw an outlined ellipse: black outline first, then fill
#[allow(dead_code)]
fn draw_outlined_ellipse(img: &mut RgbaImage, cx: i32, cy: i32, rx: i32, ry: i32, fill_c: Rgba<u8>) {
    fill_ellipse(img, cx, cy, rx + 1, ry + 1, BLACK);
    fill_ellipse(img, cx, cy, rx, ry, fill_c);
}

/// Draw an outlined rect: black outline first, then fill
fn draw_outlined_rect(img: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, fill_c: Rgba<u8>) {
    fill_rect(img, x - 1, y - 1, w + 2, h + 2, BLACK);
    fill_rect(img, x, y, w, h, fill_c);
}

/// Shade a circle with 4-tone sphere lighting (light from upper-left)
/// highlight -> light -> shadow -> deep shadow
fn shade_sphere(
    img: &mut RgbaImage,
    cx: i32, cy: i32, r: i32,
    highlight: Rgba<u8>, light: Rgba<u8>, shadow: Rgba<u8>, deep_shadow: Rgba<u8>,
) {
    if r <= 0 { return; }
    for dy in -r..=r {
        for dx in -r..=r {
            let dist_sq = dx * dx + dy * dy;
            if dist_sq > r * r { continue; }
            // Normalized position: negative = upper-left, positive = lower-right
            let nx = dx as f32 / r as f32;
            let ny = dy as f32 / r as f32;
            // Light direction from upper-left: dot product with (-0.7, -0.7)
            let light_dot = -0.7 * nx + -0.7 * ny;
            let c = if light_dot > 0.5 {
                highlight
            } else if light_dot > 0.0 {
                light
            } else if light_dot > -0.5 {
                shadow
            } else {
                deep_shadow
            };
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }
}

/// Shade an ellipse with 4-tone sphere lighting
#[allow(dead_code)]
fn shade_ellipsoid(
    img: &mut RgbaImage,
    cx: i32, cy: i32, rx: i32, ry: i32,
    highlight: Rgba<u8>, light: Rgba<u8>, shadow: Rgba<u8>, deep_shadow: Rgba<u8>,
) {
    if rx <= 0 || ry <= 0 { return; }
    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let ex = dx as f32 / rx as f32;
            let ey = dy as f32 / ry as f32;
            if ex * ex + ey * ey > 1.0 { continue; }
            let light_dot = -0.7 * ex + -0.7 * ey;
            let c = if light_dot > 0.5 {
                highlight
            } else if light_dot > 0.0 {
                light
            } else if light_dot > -0.5 {
                shadow
            } else {
                deep_shadow
            };
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }
}

/// Draw a 3-tone shaded rect (left highlight -> center -> right shadow) for cylindrical effect
fn shade_rect_cylinder(
    img: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32,
    highlight: Rgba<u8>, base: Rgba<u8>, shadow: Rgba<u8>,
) {
    for dy in 0..h as i32 {
        for dx in 0..w as i32 {
            let t = dx as f32 / (w as f32 - 1.0).max(1.0);
            let c = if t < 0.25 {
                highlight
            } else if t < 0.75 {
                base
            } else {
                shadow
            };
            set_pixel(img, x + dx, y + dy, c);
        }
    }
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

/// Ground tile 32x48 — rich green grass with 4-tone variation and detail
fn draw_ground_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    let grass_highlight = rgb(90, 180, 80);
    let grass_light = rgb(72, 160, 64);
    let grass_base = rgb(56, 140, 56);
    let grass_shadow = rgb(40, 115, 45);

    // Fill with 4-tone grass variation
    for y in 0..TILE_H as i32 {
        for x in 0..TILE as i32 {
            let h = hash_pixel(x as u32, y as u32, 42);
            let variation = h % 100;
            let base = if variation < 15 {
                grass_highlight
            } else if variation < 45 {
                grass_light
            } else if variation < 80 {
                grass_base
            } else {
                grass_shadow
            };

            // Darken the bottom 16 rows progressively for south-edge depth
            let c = if y >= 32 {
                let factor = ((y - 32) as f32) / 16.0;
                let darken_amt = (factor * 40.0) as u8;
                darken_color(base, darken_amt)
            } else {
                base
            };
            set_pixel(img, ox + x, oy + y, c);
        }
    }

    // Cross-hatch grass texture (subtle diagonal lines)
    for y in 0..40i32 {
        for x in 0..TILE as i32 {
            if (x + y) % 8 == 0 {
                blend_pixel(img, ox + x, oy + y, rgba(40, 120, 40, 30));
            }
            if (x - y + 32) % 8 == 0 {
                blend_pixel(img, ox + x, oy + y, rgba(80, 170, 70, 20));
            }
        }
    }

    // Tiny flowers and pebbles (1-2px details)
    let detail_seeds: [(u32, u32, u32); 8] = [
        (3, 5, 10), (12, 8, 20), (25, 3, 30), (7, 18, 40),
        (20, 14, 50), (15, 25, 60), (28, 20, 70), (5, 30, 80),
    ];
    for &(dx, dy, seed) in &detail_seeds {
        let h = hash_pixel(dx, dy, seed);
        let px = ox + dx as i32;
        let py = oy + dy as i32;
        if h % 3 == 0 {
            // Tiny flower
            let flower_colors = [rgb(255, 80, 80), rgb(255, 200, 50), rgb(200, 80, 255), rgb(255, 150, 200)];
            let fc = flower_colors[(h as usize / 3) % 4];
            set_pixel(img, px, py, fc);
            set_pixel(img, px + 1, py, darken_color(fc, 30));
        } else {
            // Pebble
            set_pixel(img, px, py, rgb(130, 120, 100));
        }
    }

    // Subtle grass tufts (bright blades sticking up)
    for ty in 0..5 {
        for tx in 0..4 {
            let bx = ox + tx * 8 + 1;
            let by = oy + ty * 8 + 2;
            if hash_pixel(tx as u32, ty as u32, 99) % 3 == 0 {
                let gx = bx + (hash_pixel(tx as u32, ty as u32, 77) % 6) as i32;
                let gy = by + (hash_pixel(tx as u32, ty as u32, 88) % 6) as i32;
                set_pixel(img, gx, gy, rgb(48, 160, 48));
                set_pixel(img, gx, gy - 1, rgb(70, 180, 60));
                set_pixel(img, gx + 1, gy - 1, rgb(60, 170, 55));
            }
        }
    }

    // South border darkening
    for x in 0..TILE as i32 {
        blend_pixel(img, ox + x, oy + 47, rgba(0, 0, 0, 50));
        blend_pixel(img, ox + x, oy + 46, rgba(0, 0, 0, 25));
    }
}

/// Wall tile 32x48 — indestructible heavy stone with black outline
fn draw_wall_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    let top_face_h: i32 = 30;
    let front_face_h: i32 = 18;

    // BLACK OUTLINE around entire block
    fill_rect(img, ox, oy, TILE, TILE_H, BLACK);

    // --- Top face (rows 1..29) ---
    let top_base = rgb(145, 150, 165);
    let top_light = rgb(170, 175, 190);
    let top_highlight = rgb(200, 205, 220);
    let top_shadow = rgb(120, 125, 140);

    // Fill top face with 4-tone shading (upper-left light)
    for y in 1..(top_face_h - 1) {
        for x in 1..31i32 {
            let nx = x as f32 / 30.0;
            let ny = y as f32 / (top_face_h - 2) as f32;
            let light_val = (1.0 - nx) * 0.5 + (1.0 - ny) * 0.5;
            let c = if light_val > 0.7 {
                top_highlight
            } else if light_val > 0.5 {
                top_light
            } else if light_val > 0.3 {
                top_base
            } else {
                top_shadow
            };
            set_pixel(img, ox + x, oy + y, c);
        }
    }

    // Inner bevel on top face
    fill_rect(img, ox + 4, oy + 4, 24, 22, rgb(135, 140, 155));
    fill_rect(img, ox + 4, oy + 4, 24, 1, rgb(165, 170, 185));
    fill_rect(img, ox + 4, oy + 4, 1, 22, rgb(165, 170, 185));
    fill_rect(img, ox + 4, oy + 25, 24, 1, rgb(110, 113, 125));
    fill_rect(img, ox + 27, oy + 4, 1, 22, rgb(110, 113, 125));

    // Cross pattern engraved in center
    let cross_color = rgb(118, 122, 136);
    let cross_hi = rgb(148, 153, 168);
    fill_rect(img, ox + 14, oy + 8, 4, 16, cross_color);
    fill_rect(img, ox + 8, oy + 14, 16, 4, cross_color);
    // Highlight on cross edges (upper-left lit)
    fill_rect(img, ox + 14, oy + 8, 4, 1, cross_hi);
    fill_rect(img, ox + 8, oy + 14, 1, 4, cross_hi);
    fill_rect(img, ox + 14, oy + 8, 1, 16, cross_hi);

    // Corner rivets (small circles with highlight)
    let rivet_positions = [(8, 8), (23, 8), (8, 23), (23, 23)];
    let rivet_body = rgb(105, 108, 120);
    let rivet_hi = rgb(185, 190, 205);
    let rivet_sh = rgb(85, 88, 100);
    for &(rx, ry) in &rivet_positions {
        // 3x3 rivet with shading
        fill_rect(img, ox + rx, oy + ry, 3, 3, rivet_body);
        set_pixel(img, ox + rx, oy + ry, rivet_hi);         // highlight upper-left
        set_pixel(img, ox + rx + 1, oy + ry, rivet_hi);
        set_pixel(img, ox + rx + 2, oy + ry + 2, rivet_sh); // shadow lower-right
        set_pixel(img, ox + rx + 1, oy + ry + 2, rivet_sh);
    }

    // Specular highlight spot on top face (upper-left)
    set_pixel(img, ox + 3, oy + 2, rgb(230, 235, 248));
    set_pixel(img, ox + 4, oy + 2, rgb(220, 225, 240));
    set_pixel(img, ox + 3, oy + 3, rgb(215, 220, 235));

    // ===== EDGE LINE (row 30) =====
    let edge_line = rgb(55, 57, 66);
    let edge_highlight = rgb(120, 125, 140);
    fill_rect(img, ox + 1, oy + top_face_h, 30, 1, edge_line);
    fill_rect(img, ox + 1, oy + top_face_h - 1, 8, 1, edge_highlight);

    // ===== FRONT FACE (rows 31..47) =====
    let front_top_c = rgb(95, 99, 112);
    let front_bottom_c = rgb(55, 57, 67);
    let front_mortar = rgb(65, 67, 77);

    for y in 1..front_face_h - 1 {
        let t = y as f32 / (front_face_h - 2) as f32;
        let row_color = mix_color(front_top_c, front_bottom_c, t);
        fill_rect(img, ox + 1, oy + top_face_h + y, 30, 1, row_color);
    }

    // Horizontal mortar lines every 6px
    for i in 0..3 {
        let my = oy + top_face_h + 3 + i * 5;
        if my < oy + 47 {
            fill_rect(img, ox + 1, my, 30, 1, front_mortar);
        }
    }

    // Vertical mortar lines (alternating offset)
    for row in 0..3 {
        let ry_start = oy + top_face_h + 1 + row * 5;
        let ry_end = (ry_start + 4).min(oy + 47);
        let offset = if row % 2 == 0 { 0 } else { 8 };
        for col in 0..3 {
            let mx = ox + 1 + offset + col * 16;
            if mx > ox + 1 && mx < ox + 30 {
                for y in ry_start..ry_end {
                    set_pixel(img, mx, y, front_mortar);
                }
            }
        }
    }

    // Left edge highlight on front face (light from upper-left)
    for y in 1..(front_face_h - 1) {
        let alpha = (70.0 * (1.0 - y as f32 / front_face_h as f32)) as u8;
        blend_pixel(img, ox + 1, oy + top_face_h + y, rgba(200, 200, 220, alpha));
        blend_pixel(img, ox + 2, oy + top_face_h + y, rgba(200, 200, 220, alpha / 2));
    }

    // Right edge shadow on front face
    for y in 1..(front_face_h - 1) {
        blend_pixel(img, ox + 30, oy + top_face_h + y, rgba(0, 0, 0, 50));
        blend_pixel(img, ox + 29, oy + top_face_h + y, rgba(0, 0, 0, 25));
    }
}

/// Brick tile 32x48 — destructible brown brick with black outline
fn draw_brick_tile(img: &mut RgbaImage, ox: i32, oy: i32) {
    let top_face_h: i32 = 30;
    let front_face_h: i32 = 18;

    // BLACK OUTLINE around entire block
    fill_rect(img, ox, oy, TILE, TILE_H, BLACK);

    // --- Top face colors ---
    let top_mortar = rgb(190, 175, 150);
    let brick_base = rgb(200, 130, 75);
    let brick_hi = rgb(225, 165, 105);
    let brick_shadow = rgb(165, 100, 55);
    let brick_dark = rgb(140, 82, 42);

    // Fill top face with mortar
    fill_rect(img, ox + 1, oy + 1, 30, (top_face_h - 2) as u32, top_mortar);

    // Brick layout on top face (viewed from above)
    let brick_w: i32 = 13;
    let brick_h: i32 = 6;
    for row in 0..4 {
        let offset = if row % 2 == 1 { 7 } else { 0 };
        let by = oy + 1 + row * (brick_h + 1);
        for col in -1..3 {
            let bx = ox + 1 + col * (brick_w + 1) + offset;
            let draw_h = brick_h.min((oy + top_face_h - 1) - (by + 1));
            if draw_h <= 0 { continue; }

            // Each brick has 4 shading zones
            for bdy in 0..draw_h {
                for bdx in 0..brick_w {
                    let px = bx + bdx;
                    let py = by + bdy;
                    if px <= ox || px >= ox + 31 || py <= oy || py >= oy + top_face_h - 1 {
                        continue;
                    }
                    let nx = bdx as f32 / brick_w as f32;
                    let ny = bdy as f32 / draw_h as f32;
                    let c = if nx < 0.15 || ny < 0.15 {
                        brick_hi
                    } else if nx > 0.85 || ny > 0.85 {
                        brick_shadow
                    } else {
                        brick_base
                    };
                    set_pixel(img, px, py, c);
                }
            }

            // Random cracks
            let seed = (row * 5 + col + 3) as u32;
            if hash_pixel(col as u32, row as u32, seed) % 3 == 0 {
                let crx = bx + 3 + (hash_pixel(row as u32, col as u32, 55) % 7) as i32;
                let cry = by + 2 + (hash_pixel(col as u32, row as u32, 66) % 3) as i32;
                if cry < oy + top_face_h - 1 && crx > ox && crx < ox + 31 {
                    set_pixel(img, crx, cry, brick_dark);
                    set_pixel(img, crx + 1, cry, brick_shadow);
                    set_pixel(img, crx, cry + 1, brick_dark);
                }
            }
        }
    }

    // Top-left highlight (light from upper-left)
    for x in 1..31i32 {
        blend_pixel(img, ox + x, oy + 1, rgba(255, 230, 200, 60));
    }
    for y in 1..(top_face_h - 1) {
        blend_pixel(img, ox + 1, oy + y, rgba(255, 230, 200, 50));
    }
    // Right edge subtle shadow
    for y in 1..(top_face_h - 1) {
        blend_pixel(img, ox + 30, oy + y, rgba(0, 0, 0, 30));
    }

    // ===== EDGE LINE (row 30) =====
    let edge_line = rgb(125, 85, 50);
    let edge_highlight = rgb(180, 130, 80);
    fill_rect(img, ox + 1, oy + top_face_h, 30, 1, edge_line);
    fill_rect(img, ox + 1, oy + top_face_h - 1, 6, 1, edge_highlight);

    // ===== FRONT FACE (rows 31..47) =====
    let front_brick_top = rgb(165, 105, 60);
    let front_brick_bottom = rgb(115, 70, 35);
    let front_mortar = rgb(145, 130, 110);
    let front_brick_hi = rgb(180, 120, 72);

    for y in 1..(front_face_h - 1) {
        let t = y as f32 / (front_face_h - 2) as f32;
        let row_color = mix_color(front_brick_top, front_brick_bottom, t);
        fill_rect(img, ox + 1, oy + top_face_h + y, 30, 1, row_color);
    }

    // Front face mortar lines
    let front_brick_rows: i32 = 3;
    let front_row_h: i32 = front_face_h / front_brick_rows;
    for i in 1..front_brick_rows {
        let my = oy + top_face_h + i * front_row_h;
        if my < oy + 47 {
            fill_rect(img, ox + 1, my, 30, 1, front_mortar);
        }
    }

    // Vertical mortar on front face
    for row in 0..front_brick_rows {
        let ry_start = oy + top_face_h + row * front_row_h + 1;
        let ry_end = (ry_start + front_row_h - 1).min(oy + 47);
        let offset = if row % 2 == 0 { 0 } else { 8 };
        for col in 0..3 {
            let mx = ox + 1 + offset + col * 11;
            if mx > ox + 1 && mx < ox + 30 {
                for y in ry_start..ry_end {
                    set_pixel(img, mx, y, front_mortar);
                }
            }
        }
    }

    // Brick highlight on front face (top edge of each brick row)
    for row in 0..front_brick_rows {
        let hy = oy + top_face_h + row * front_row_h + 1;
        if hy < oy + 47 {
            fill_rect(img, ox + 2, hy, 28, 1, front_brick_hi);
        }
    }

    // Left edge highlight on front face
    for y in 1..(front_face_h - 1) {
        let alpha = (55.0 * (1.0 - y as f32 / front_face_h as f32)) as u8;
        blend_pixel(img, ox + 1, oy + top_face_h + y, rgba(230, 190, 150, alpha));
    }

    // Right edge shadow on front face
    for y in 1..(front_face_h - 1) {
        blend_pixel(img, ox + 30, oy + top_face_h + y, rgba(0, 0, 0, 45));
        blend_pixel(img, ox + 29, oy + top_face_h + y, rgba(0, 0, 0, 20));
    }

    // Cracks on front face for fragile look
    for i in 0..4u32 {
        let cx = ox + 4 + (hash_pixel(i, 0, 123) % 22) as i32;
        let cy = oy + top_face_h + 2 + (hash_pixel(i, 1, 456) % 12) as i32;
        if cy < oy + 46 && cx > ox + 1 && cx < ox + 29 {
            set_pixel(img, cx, cy, darken_color(front_brick_bottom, 25));
            set_pixel(img, cx + 1, cy + 1, darken_color(front_brick_bottom, 18));
            set_pixel(img, cx - 1, cy + 1, darken_color(front_brick_bottom, 12));
        }
    }
}

// =========================================================================
// Players: 4 colors x 4 directions x 3 frames  (384 x 128, 32x32 per frame)
// =========================================================================
fn generate_players(out: &Path) {
    let accent_colors: [(u8, u8, u8); 4] = [
        (50, 120, 220),  // Blue
        (220, 60, 50),   // Red
        (50, 180, 70),   // Green
        (220, 200, 40),  // Yellow
    ];

    let cols = 12u32;
    let rows = 4u32;
    let mut img = RgbaImage::new(TILE * cols, TILE * rows);

    for (row, &(ar, ag, ab)) in accent_colors.iter().enumerate() {
        let accent = rgb(ar, ag, ab);
        let accent_light = lighten_color(accent, 40);
        let accent_dark = darken_color(accent, 50);

        for dir in 0..4u32 {
            for frame in 0..3u32 {
                let col = dir * 3 + frame;
                let ox = (col * TILE) as i32;
                let oy = (row as u32 * TILE) as i32;
                fill_rect(&mut img, ox, oy, TILE, TILE, TRANSPARENT);
                draw_bomberman(&mut img, ox, oy, dir, frame, accent, accent_light, accent_dark);
            }
        }
    }

    img.save(out.join("players.png")).unwrap();
    println!("  players.png (4 colors x 4 dirs x 3 frames)");
}

/// Multi-stop color gradient: given t in [0,1] and N color stops evenly spaced,
/// smoothly interpolate between them.
fn multi_lerp(t: f32, stops: &[Rgba<u8>]) -> Rgba<u8> {
    let t = t.clamp(0.0, 1.0);
    let n = stops.len();
    if n == 0 { return rgba(0, 0, 0, 255); }
    if n == 1 { return stops[0]; }
    let seg = (n - 1) as f32;
    let idx = (t * seg).min(seg - 0.001);
    let i = idx as usize;
    let local_t = idx - i as f32;
    mix_color(stops[i], stops[i + 1], local_t)
}

/// Draw a sphere with smooth per-pixel gradient lighting (upper-left light source).
/// Uses 5 color stops blended via distance from light.
fn smooth_sphere(
    img: &mut RgbaImage,
    cx: i32, cy: i32, r: i32,
    stops: &[Rgba<u8>],  // highlight -> light -> mid -> shadow -> deep
) {
    if r <= 0 { return; }
    let rf = r as f32;
    let light_x = cx as f32 - rf * 0.4;
    let light_y = cy as f32 - rf * 0.4;
    let max_dist = rf * 1.8;
    for dy in -(r + 1)..=(r + 1) {
        for dx in -(r + 1)..=(r + 1) {
            let px = cx + dx;
            let py = cy + dy;
            let dist_sq = (dx * dx + dy * dy) as f32;
            let edge_r = rf + 0.5;
            if dist_sq > edge_r * edge_r { continue; }
            // Anti-alias the edge
            let dist_from_center = dist_sq.sqrt();
            if dist_from_center > rf {
                // Sub-pixel edge: semi-transparent
                let alpha = ((edge_r - dist_from_center) * 255.0).clamp(0.0, 255.0) as u8;
                let dt = ((px as f32 - light_x).powi(2) + (py as f32 - light_y).powi(2)).sqrt();
                let t = (dt / max_dist).clamp(0.0, 1.0);
                let mut c = multi_lerp(t, stops);
                c[3] = alpha;
                blend_pixel(img, px, py, c);
            } else {
                let dt = ((px as f32 - light_x).powi(2) + (py as f32 - light_y).powi(2)).sqrt();
                let t = (dt / max_dist).clamp(0.0, 1.0);
                let c = multi_lerp(t, stops);
                set_pixel(img, px, py, c);
            }
        }
    }
}

/// Draw an anti-aliased circle outline. Full black for main outline pixels,
/// semi-transparent at sub-pixel edges for smoothness.
fn aa_circle_outline(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, thickness: f32) {
    let rf = r as f32;
    let outer = rf + thickness * 0.5;
    let inner = rf - thickness * 0.5;
    let span = (outer + 1.0) as i32;
    for dy in -span..=span {
        for dx in -span..=span {
            let d = ((dx * dx + dy * dy) as f32).sqrt();
            if d > outer + 0.7 || d < inner - 0.7 { continue; }
            let alpha;
            if d >= inner && d <= outer {
                alpha = 255;
            } else if d > outer {
                alpha = ((outer + 0.7 - d) / 0.7 * 255.0).clamp(0.0, 255.0) as u8;
            } else {
                alpha = ((d - (inner - 0.7)) / 0.7 * 255.0).clamp(0.0, 255.0) as u8;
            }
            if alpha > 0 {
                blend_pixel(img, cx + dx, cy + dy, rgba(0, 0, 0, alpha));
            }
        }
    }
}

/// Draw a barrel-shaped body (wider at center) with cylindrical shading and cloth texture.
fn draw_barrel_body(
    img: &mut RgbaImage,
    cx: i32, top_y: i32, height: i32, base_half_w: i32,
    highlight: Rgba<u8>, light: Rgba<u8>, shadow: Rgba<u8>,
) {
    let center_dy = height as f32 * 0.45;
    for dy in 0..height {
        // Barrel shape: widest at center_dy, narrower at top and bottom
        let dist_from_center = ((dy as f32 - center_dy) / center_dy).abs();
        let squeeze = (dist_from_center * 1.5).min(1.0);
        let hw = base_half_w as f32 - squeeze * 1.5;
        let hw_i = hw.round() as i32;
        for dx in -hw_i..=hw_i {
            let t = (dx as f32 + hw) / (2.0 * hw);
            // Smooth cylindrical shading using cosine falloff
            let shade = (t * std::f32::consts::PI).cos() * 0.5 + 0.5; // 1 at left, 0 at right
            let c = if shade > 0.65 {
                let local = (shade - 0.65) / 0.35;
                mix_color(light, highlight, local)
            } else if shade > 0.35 {
                light
            } else {
                let local = (0.35 - shade) / 0.35;
                mix_color(light, shadow, local)
            };
            // Cloth texture: subtle darkening every 2 rows
            let py = top_y + dy;
            let mut final_c = c;
            if dy % 3 == 2 {
                final_c = mix_color(c, rgba(0, 0, 0, 255), 0.04);
            }
            set_pixel(img, cx + dx, py, final_c);
        }
    }
}

/// Draw a single Bomberman character with high-quality pixel art shading
fn draw_bomberman(
    img: &mut RgbaImage,
    ox: i32,
    oy: i32,
    dir: u32,
    frame: u32,
    accent: Rgba<u8>,
    accent_light: Rgba<u8>,
    accent_dark: Rgba<u8>,
) {
    // 5-stop head sphere gradient (highlight -> cream -> warm gray -> cool shadow -> edge)
    let head_stops = [
        rgb(255, 255, 255),   // pure white highlight
        rgb(248, 244, 238),   // cream
        rgb(228, 224, 218),   // warm mid
        rgb(200, 196, 192),   // cool shadow
        rgb(170, 167, 165),   // dark edge
    ];

    // Body shading colors
    let body_highlight = rgb(252, 252, 255);
    let body_light = rgb(240, 240, 245);
    let body_shadow = rgb(205, 205, 215);
    let body_deep = rgb(180, 180, 192);

    // Skin color for hands
    let skin_light = rgb(248, 216, 184);
    let skin_mid = rgb(240, 200, 168);
    let skin_shadow = rgb(220, 180, 148);

    // Walk animation body bob (stride peaks)
    let body_bob: i32 = match frame {
        0 | 2 => 1,
        _ => 0,
    };

    let cx = ox + 16;

    // === GROUND SHADOW (perspective ellipse) ===
    // Larger, softer shadow for realism
    for dy in -2i32..=2 {
        for dx in -5i32..=5 {
            let ex = dx as f32 / 5.0;
            let ey = dy as f32 / 2.0;
            if ex * ex + ey * ey <= 1.0 {
                let edge_dist = 1.0 - (ex * ex + ey * ey);
                let alpha = (edge_dist * 100.0).min(60.0) as u8;
                blend_pixel(img, cx + dx, oy + 29 + dy, rgba(0, 0, 0, alpha));
            }
        }
    }

    let head_cy = oy + 10 + body_bob;
    let body_top = oy + 17 + body_bob;

    // Leg stride offset and arm swing
    let leg_offset: i32 = match frame {
        0 => 2,
        2 => -2,
        _ => 0,
    };
    let arm_swing: i32 = match frame {
        0 => 1,
        2 => -1,
        _ => 0,
    };

    // === LEGS (back to front draw order) ===
    let leg_y = body_top + 8;

    // Helper closure: draw one leg with knee line and cylindrical shading
    let draw_leg = |img: &mut RgbaImage, lx: i32, ly: i32| {
        // Outline
        fill_rect(img, lx - 1, ly - 1, 6, 7, rgb(0, 0, 0));
        // Upper leg (white, cylindrical)
        for dy in 0..3 {
            for dx in 0..4 {
                let t = dx as f32 / 3.0;
                let shade = (t * std::f32::consts::PI).cos() * 0.5 + 0.5;
                let c = if shade > 0.6 {
                    mix_color(body_light, body_highlight, (shade - 0.6) / 0.4)
                } else {
                    mix_color(body_shadow, body_light, shade / 0.6)
                };
                set_pixel(img, lx + dx, ly + dy, c);
            }
        }
        // Knee line (subtle darker)
        for dx in 0..4 {
            blend_pixel(img, lx + dx, ly + 2, rgba(0, 0, 0, 25));
        }
    };

    // Helper closure: draw one shoe (elliptical, accent colored)
    let draw_shoe = |img: &mut RgbaImage, sx: i32, sy: i32,
                     al: Rgba<u8>, am: Rgba<u8>, ad: Rgba<u8>| {
        // Shoe outline (elliptical shape)
        for dy in -1i32..=2 {
            for dx in -1i32..=5 {
                let ex = (dx as f32 - 2.0) / 3.0;
                let ey = (dy as f32 - 0.5) / 1.8;
                if ex * ex + ey * ey <= 1.0 {
                    set_pixel(img, sx + dx, sy + dy, rgb(0, 0, 0));
                }
            }
        }
        // Shoe fill with gradient
        for dy in 0i32..=1 {
            for dx in 0i32..=4 {
                let ex = (dx as f32 - 2.0) / 2.5;
                let ey = (dy as f32 - 0.3) / 1.2;
                if ex * ex + ey * ey <= 1.0 {
                    let t = dx as f32 / 4.0;
                    let c = if t < 0.3 {
                        al
                    } else if t < 0.7 {
                        am
                    } else {
                        ad
                    };
                    set_pixel(img, sx + dx, sy + dy, c);
                }
            }
        }
        // Specular highlight on shoe top
        blend_pixel(img, sx + 1, sy, rgba(255, 255, 255, 50));
        // Dark sole line
        blend_pixel(img, sx + 1, sy + 1, rgba(0, 0, 0, 40));
        blend_pixel(img, sx + 2, sy + 1, rgba(0, 0, 0, 40));
        blend_pixel(img, sx + 3, sy + 1, rgba(0, 0, 0, 40));
    };

    // Left leg
    let ll_x = cx - 5 + leg_offset;
    draw_leg(img, ll_x, leg_y);
    draw_shoe(img, ll_x - 1, leg_y + 3, accent_light, accent, accent_dark);

    // Right leg
    let rl_x = cx + 1 - leg_offset;
    draw_leg(img, rl_x, leg_y);
    draw_shoe(img, rl_x - 1, leg_y + 3, accent_light, accent, accent_dark);

    // === BODY (barrel-shaped with cloth texture) ===
    // Body outline: barrel shape (1px wider than fill for outline)
    {
        let bh = 8i32;
        let base_hw = 6i32; // same as fill, +1.0 below gives 1px outline
        let center_dy = bh as f32 * 0.45;
        for dy in 0..bh {
            let dist_from_center = ((dy as f32 - center_dy) / center_dy).abs();
            let squeeze = (dist_from_center * 1.5).min(1.0);
            let hw = base_hw as f32 - squeeze * 1.5 + 1.0;
            let hw_i = hw.round() as i32;
            for dx in -hw_i..=hw_i {
                set_pixel(img, cx + dx, body_top - 1 + dy, rgb(0, 0, 0));
            }
        }
        // Top and bottom outline rows
        for dx in -6i32..=6 {
            set_pixel(img, cx + dx, body_top - 1, rgb(0, 0, 0));
        }
    }
    // Body fill
    draw_barrel_body(img, cx, body_top, 8, 6,
        body_highlight, body_light, body_shadow);

    // Collar line (darker where head shadow falls on body)
    for dx in -5i32..=5 {
        blend_pixel(img, cx + dx, body_top, rgba(0, 0, 0, 30));
    }

    // === BELT / WAISTBAND (5px tall, accent colored with buckle) ===
    let belt_y = body_top + 4;
    let belt_h = 5i32;
    let belt_hw = 6i32;
    // Belt with smooth cylindrical gradient
    for dy in 0..belt_h {
        for dx in -belt_hw..=belt_hw {
            let t = (dx as f32 + belt_hw as f32) / (2.0 * belt_hw as f32);
            let shade = (t * std::f32::consts::PI).cos() * 0.5 + 0.5;
            let c = if shade > 0.6 {
                mix_color(accent, accent_light, (shade - 0.6) / 0.4)
            } else {
                mix_color(accent_dark, accent, shade / 0.6)
            };
            set_pixel(img, cx + dx, belt_y + dy, c);
        }
    }
    // Belt top highlight line
    for dx in -belt_hw..=belt_hw {
        blend_pixel(img, cx + dx, belt_y, rgba(255, 255, 255, 55));
    }
    // Belt bottom shadow line
    for dx in -belt_hw..=belt_hw {
        blend_pixel(img, cx + dx, belt_y + belt_h - 1, rgba(0, 0, 0, 45));
    }
    // Belt buckle (2x3 brighter rectangle in center)
    for dy in 1..4 {
        for dx in -1i32..=1 {
            let buckle_c = lighten_color(accent_light, 30);
            set_pixel(img, cx + dx, belt_y + dy, buckle_c);
        }
    }
    // Buckle outline
    blend_pixel(img, cx - 2, belt_y + 1, rgba(0, 0, 0, 50));
    blend_pixel(img, cx - 2, belt_y + 2, rgba(0, 0, 0, 50));
    blend_pixel(img, cx - 2, belt_y + 3, rgba(0, 0, 0, 50));
    blend_pixel(img, cx + 2, belt_y + 1, rgba(0, 0, 0, 50));
    blend_pixel(img, cx + 2, belt_y + 2, rgba(0, 0, 0, 50));
    blend_pixel(img, cx + 2, belt_y + 3, rgba(0, 0, 0, 50));

    // === ARMS (4px wide, 6px long, cylindrical with hands) ===
    let arm_top = body_top + 1;
    let arm_len = 6i32;
    let arm_w = 4i32;

    // Helper closure: draw one arm with cylindrical shading and hand
    let draw_arm = |img: &mut RgbaImage, ax: i32, ay: i32, flip: bool| {
        // Arm outline
        fill_rect(img, ax - 1, ay - 1, (arm_w + 2) as u32, (arm_len + 2) as u32, rgb(0, 0, 0));
        // Arm cylindrical fill
        for dy in 0..arm_len {
            for dx in 0..arm_w {
                let t = if flip { 1.0 - dx as f32 / (arm_w - 1) as f32 }
                        else { dx as f32 / (arm_w - 1) as f32 };
                let shade = (t * std::f32::consts::PI).cos() * 0.5 + 0.5;
                let c = if shade > 0.6 {
                    mix_color(body_light, body_highlight, (shade - 0.6) / 0.4)
                } else {
                    mix_color(body_deep, body_light, shade / 0.6)
                };
                set_pixel(img, ax + dx, ay + dy, c);
            }
        }
        // Hand (3x2 oval, skin colored)
        let hx = ax;
        let hy = ay + arm_len;
        fill_rect(img, hx - 1, hy - 1, (arm_w + 1) as u32, 3, rgb(0, 0, 0));
        for dx in 0..3 {
            set_pixel(img, hx + dx, hy, if dx == 0 { skin_light } else if dx == 1 { skin_mid } else { skin_shadow });
            set_pixel(img, hx + dx, hy + 1, if dx == 0 { skin_mid } else { skin_shadow });
        }
    };

    match dir {
        2 => {
            // LEFT: left arm prominent, slightly angled out
            let ax = cx - 9 - arm_swing;
            draw_arm(img, ax, arm_top, false);
        }
        3 => {
            // RIGHT: right arm prominent
            let ax = cx + 6 + arm_swing;
            draw_arm(img, ax, arm_top, true);
        }
        _ => {
            // FRONT/BACK: both arms visible, swinging opposite legs
            let la_x = cx - 9 + arm_swing;
            draw_arm(img, la_x, arm_top, false);
            let ra_x = cx + 6 - arm_swing;
            draw_arm(img, ra_x, arm_top, true);
        }
    }

    // === HEAD (smooth gradient sphere with AA outline) ===
    let head_r = 7i32;

    // Anti-aliased black outline
    aa_circle_outline(img, cx, head_cy, head_r + 1, 1.4);

    // Smooth 5-stop gradient sphere
    smooth_sphere(img, cx, head_cy, head_r, &head_stops);

    // 3/4 perspective crown highlight (flattened ellipse near top)
    for dx in -3i32..=3 {
        let ex = dx as f32 / 3.0;
        if ex * ex <= 1.0 {
            blend_pixel(img, cx + dx, head_cy - 5, rgba(255, 255, 255, 60));
        }
    }
    for dx in -2i32..=2 {
        blend_pixel(img, cx + dx, head_cy - 6, rgba(255, 255, 255, 35));
    }

    // Specular highlight (2x2 bright spot upper-left)
    set_pixel(img, cx - 3, head_cy - 4, rgb(255, 255, 255));
    set_pixel(img, cx - 2, head_cy - 4, rgb(255, 255, 255));
    set_pixel(img, cx - 3, head_cy - 3, rgb(255, 255, 255));
    blend_pixel(img, cx - 2, head_cy - 3, rgba(255, 255, 255, 200));
    // Soft glow around specular
    blend_pixel(img, cx - 4, head_cy - 4, rgba(255, 255, 255, 80));
    blend_pixel(img, cx - 1, head_cy - 4, rgba(255, 255, 255, 80));
    blend_pixel(img, cx - 3, head_cy - 5, rgba(255, 255, 255, 60));
    blend_pixel(img, cx - 2, head_cy - 5, rgba(255, 255, 255, 60));

    // Cheek blush (warm pink spots on lower face)
    if dir == 0 || dir == 2 || dir == 3 {
        let blush_alpha = 45u8;
        if dir == 0 {
            // Both cheeks
            blend_pixel(img, cx - 4, head_cy + 2, rgba(230, 140, 130, blush_alpha));
            blend_pixel(img, cx - 3, head_cy + 2, rgba(230, 140, 130, blush_alpha));
            blend_pixel(img, cx + 3, head_cy + 2, rgba(230, 140, 130, blush_alpha));
            blend_pixel(img, cx + 4, head_cy + 2, rgba(230, 140, 130, blush_alpha));
        } else if dir == 2 {
            blend_pixel(img, cx - 4, head_cy + 2, rgba(230, 140, 130, blush_alpha));
            blend_pixel(img, cx - 3, head_cy + 2, rgba(230, 140, 130, blush_alpha));
        } else {
            blend_pixel(img, cx + 3, head_cy + 2, rgba(230, 140, 130, blush_alpha));
            blend_pixel(img, cx + 4, head_cy + 2, rgba(230, 140, 130, blush_alpha));
        }
    }

    // === ANTENNA (1px stem with sphere-shaded tip, kept in-bounds) ===
    // Tip at oy+1, stem bridges down to top of head
    let tip_cy = oy + 2 + body_bob;
    let ant_base = head_cy - head_r; // top of head sphere
    // Stem (1px wide, from just below tip down to head top)
    for sy in (tip_cy + 2)..ant_base {
        let t = (sy - tip_cy) as f32 / (ant_base - tip_cy).max(1) as f32;
        let gray = (60.0 + t * 25.0) as u8;
        set_pixel(img, cx, sy, rgb(gray, gray, gray + 5));
    }
    // Semi-transparent AA on stem sides
    blend_pixel(img, cx - 1, tip_cy + 2, rgba(0, 0, 0, 40));
    blend_pixel(img, cx + 1, tip_cy + 2, rgba(0, 0, 0, 40));

    // Colored tip ball (radius 1 to stay in bounds, with mini shading)
    let tip_stops = [accent_light, accent_light, accent, accent_dark, darken_color(accent_dark, 20)];
    // Outline the tip
    aa_circle_outline(img, cx, tip_cy, 2, 1.0);
    // Fill with mini gradient
    smooth_sphere(img, cx, tip_cy, 1, &tip_stops);

    // === FACE DETAILS (direction-dependent) ===
    match dir {
        0 => {
            // DOWN (front face): both eyes, mouth
            let eye_y = head_cy - 1;
            // Left eye: 3x3 with pupil, sclera, highlight
            // Sclera (white background)
            set_pixel(img, cx - 4, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx - 3, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx - 2, eye_y - 1, rgb(250, 250, 250));
            set_pixel(img, cx - 4, eye_y, rgb(255, 255, 255));
            set_pixel(img, cx - 2, eye_y, rgb(245, 245, 245));
            set_pixel(img, cx - 4, eye_y + 1, rgb(248, 248, 248));
            set_pixel(img, cx - 3, eye_y + 1, rgb(245, 245, 245));
            set_pixel(img, cx - 2, eye_y + 1, rgb(240, 240, 240));
            // Pupil (center black)
            set_pixel(img, cx - 3, eye_y, rgb(15, 15, 20));
            // Highlight (upper-left)
            set_pixel(img, cx - 4, eye_y - 1, rgb(255, 255, 255));

            // Right eye (mirror)
            set_pixel(img, cx + 2, eye_y - 1, rgb(250, 250, 250));
            set_pixel(img, cx + 3, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx + 4, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx + 2, eye_y, rgb(245, 245, 245));
            set_pixel(img, cx + 4, eye_y, rgb(255, 255, 255));
            set_pixel(img, cx + 2, eye_y + 1, rgb(240, 240, 240));
            set_pixel(img, cx + 3, eye_y + 1, rgb(245, 245, 245));
            set_pixel(img, cx + 4, eye_y + 1, rgb(248, 248, 248));
            // Pupil
            set_pixel(img, cx + 3, eye_y, rgb(15, 15, 20));
            // Highlight
            set_pixel(img, cx + 2, eye_y - 1, rgb(255, 255, 255));

            // Mouth (small warm pink curve)
            set_pixel(img, cx - 1, head_cy + 3, rgb(195, 105, 85));
            set_pixel(img, cx, head_cy + 3, rgb(185, 95, 75));
            set_pixel(img, cx + 1, head_cy + 3, rgb(195, 105, 85));
            // Slight curve corners (up)
            blend_pixel(img, cx - 2, head_cy + 2, rgba(195, 105, 85, 100));
            blend_pixel(img, cx + 2, head_cy + 2, rgba(195, 105, 85, 100));
        }
        1 => {
            // UP (back of head): colored band detail, subtle hair lines
            // Accent band on back
            for dx in -4i32..=4 {
                let t = (dx as f32 + 4.0) / 8.0;
                let c = mix_color(accent_light, accent_dark, t);
                set_pixel(img, cx + dx, head_cy + 1, c);
                set_pixel(img, cx + dx, head_cy + 2, darken_color(c, 15));
            }
            // Hair detail (subtle shadow lines)
            blend_pixel(img, cx - 2, head_cy - 3, rgba(0, 0, 0, 20));
            blend_pixel(img, cx, head_cy - 2, rgba(0, 0, 0, 15));
            blend_pixel(img, cx + 2, head_cy - 1, rgba(0, 0, 0, 20));
            blend_pixel(img, cx - 1, head_cy, rgba(0, 0, 0, 15));
            blend_pixel(img, cx + 1, head_cy + 1, rgba(0, 0, 0, 15));
        }
        2 => {
            // LEFT profile: one eye on left side
            let eye_y = head_cy - 1;
            // Sclera
            set_pixel(img, cx - 5, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx - 4, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx - 3, eye_y - 1, rgb(250, 250, 250));
            set_pixel(img, cx - 5, eye_y, rgb(255, 255, 255));
            set_pixel(img, cx - 3, eye_y, rgb(245, 245, 245));
            set_pixel(img, cx - 5, eye_y + 1, rgb(248, 248, 248));
            set_pixel(img, cx - 4, eye_y + 1, rgb(245, 245, 245));
            set_pixel(img, cx - 3, eye_y + 1, rgb(240, 240, 240));
            // Pupil (looking left)
            set_pixel(img, cx - 5, eye_y, rgb(15, 15, 20));
            // Highlight
            set_pixel(img, cx - 5, eye_y - 1, rgb(255, 255, 255));
            // Mouth
            set_pixel(img, cx - 5, head_cy + 3, rgb(195, 105, 85));
            set_pixel(img, cx - 4, head_cy + 3, rgb(185, 95, 75));
            blend_pixel(img, cx - 6, head_cy + 2, rgba(195, 105, 85, 100));
        }
        _ => {
            // RIGHT profile: one eye on right side
            let eye_y = head_cy - 1;
            // Sclera
            set_pixel(img, cx + 3, eye_y - 1, rgb(250, 250, 250));
            set_pixel(img, cx + 4, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx + 5, eye_y - 1, rgb(255, 255, 255));
            set_pixel(img, cx + 3, eye_y, rgb(245, 245, 245));
            set_pixel(img, cx + 5, eye_y, rgb(255, 255, 255));
            set_pixel(img, cx + 3, eye_y + 1, rgb(240, 240, 240));
            set_pixel(img, cx + 4, eye_y + 1, rgb(245, 245, 245));
            set_pixel(img, cx + 5, eye_y + 1, rgb(248, 248, 248));
            // Pupil (looking right)
            set_pixel(img, cx + 5, eye_y, rgb(15, 15, 20));
            // Highlight
            set_pixel(img, cx + 5, eye_y - 1, rgb(255, 255, 255));
            // Mouth
            set_pixel(img, cx + 4, head_cy + 3, rgb(185, 95, 75));
            set_pixel(img, cx + 5, head_cy + 3, rgb(195, 105, 85));
            blend_pixel(img, cx + 6, head_cy + 2, rgba(195, 105, 85, 100));
        }
    }
}

// =========================================================================
// Bomb: 3 animation frames (pulse) — 96x32 (3 frames of 32x32)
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
    let cx = ox + 16;
    let cy = oy + 18;

    // Bomb radius pulses: 9/10/11
    let r: i32 = match frame {
        0 => 9,
        1 => 10,
        _ => 11,
    };

    // Elliptical ground shadow
    blend_ellipse(img, cx, cy + r + 2, r + 1, 3, rgba(0, 0, 0, 70));

    // BLACK OUTLINE around the sphere
    fill_circle(img, cx, cy, r + 1, BLACK);

    // 4-tone sphere shading on bomb body
    shade_sphere(img, cx, cy, r,
        rgb(80, 80, 90),     // highlight (dark gray, it's a dark bomb)
        rgb(50, 50, 58),     // light
        rgb(35, 35, 40),     // shadow
        rgb(15, 15, 20),     // deep shadow
    );

    // Specular highlight (white 2x2 spot at upper-left)
    set_pixel(img, cx - 3, cy - 3, rgb(140, 140, 155));
    set_pixel(img, cx - 2, cy - 3, rgb(130, 130, 145));
    set_pixel(img, cx - 3, cy - 2, rgb(120, 120, 135));
    set_pixel(img, cx - 2, cy - 2, rgb(110, 110, 125));

    // Cross-shaped ridges on the surface
    let ridge_color = rgb(60, 60, 70);
    for dx in -(r - 2)..=(r - 2) {
        let dist_sq = dx * dx;
        if dist_sq < r * r {
            set_pixel(img, cx + dx, cy, ridge_color);
        }
    }
    for dy in -(r - 2)..=(r - 2) {
        let dist_sq = dy * dy;
        if dist_sq < r * r {
            set_pixel(img, cx, cy + dy, ridge_color);
        }
    }

    // Fuse on top (brown line going up-right, 3px)
    let fuse_base_y = cy - r + 1;
    let fuse_c = rgb(150, 110, 55);
    let fuse_dark = rgb(110, 80, 40);
    set_pixel(img, cx, fuse_base_y, fuse_c);
    set_pixel(img, cx, fuse_base_y - 1, fuse_c);
    set_pixel(img, cx + 1, fuse_base_y - 2, fuse_dark);

    // Spark at fuse tip — animated per frame
    let spark_x = cx + 1;
    let spark_y = fuse_base_y - 3;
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
// Explosion: 5 frames — 160x32 (5 frames of 32x32)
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

/// Explosion frame with 3/4 perspective: horizontal arms full width,
/// vertical arms compressed to ~60% to match the tilted camera view.
/// Ground-hugging elliptical glow, debris particles, and smoke wisps.
fn draw_explosion_frame(img: &mut RgbaImage, ox: i32, oy: i32, frame: u32) {
    let cx = ox + 16;
    let cy = oy + 16;

    // Perspective compression: vertical = 60% of horizontal
    const V_RATIO: f32 = 0.60;

    // Frame parameters: (h_arm, h_width, core_rx, core_ry, alpha_mult)
    let (h_arm, h_w, core_rx, alpha_mult): (i32, i32, i32, f32) = match frame {
        0 => (5, 5, 4, 1.0),
        1 => (9, 6, 5, 1.0),
        2 => (13, 7, 7, 0.95),
        3 => (14, 6, 6, 0.65),
        _ => (15, 5, 5, 0.35),
    };
    let v_arm = (h_arm as f32 * V_RATIO) as i32;
    let v_w = (h_w as f32 * 0.8) as i32; // vertical arm is narrower too
    let core_ry = (core_rx as f32 * V_RATIO) as i32;

    let h_half = h_w / 2;
    let v_half = v_w / 2;
    let alpha = (255.0 * alpha_mult) as u8;

    // Color layers (outer → inner)
    let outer_red = rgba(180, 40, 0, (180.0 * alpha_mult) as u8);
    let mid_orange = rgba(255, 130, 15, alpha);
    let inner_yellow = rgba(255, 225, 70, alpha);
    let core_white = rgba(255, 255, 220, alpha);

    // ── Ground glow: wide ellipse pressed flat on the ground plane ──
    let glow_a = (65.0 * alpha_mult) as u8;
    blend_ellipse(img, cx, cy + 3, h_arm + 3, (v_arm / 2) + 2, rgba(255, 60, 0, glow_a / 2));
    blend_ellipse(img, cx, cy + 2, h_arm + 1, (v_arm / 2) + 1, rgba(255, 100, 0, glow_a));

    // ── Horizontal arm (full width, perspective-correct height) ──
    for dx in -h_arm..=h_arm {
        for dy in -h_half..=h_half {
            let da = dx.abs() as f32 / h_arm.max(1) as f32;
            let dc = dy.abs() as f32 / h_half.max(1) as f32;
            let dist = da.max(dc);
            let c = if dist > 0.78 { outer_red }
                    else if dist > 0.50 { mid_orange }
                    else if dist > 0.22 { inner_yellow }
                    else { core_white };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // ── Vertical arm (compressed by V_RATIO) ──
    for dy in -v_arm..=v_arm {
        for dx in -v_half..=v_half {
            let da = dy.abs() as f32 / v_arm.max(1) as f32;
            let dc = dx.abs() as f32 / v_half.max(1) as f32;
            let dist = da.max(dc);
            let c = if dist > 0.78 { outer_red }
                    else if dist > 0.50 { mid_orange }
                    else if dist > 0.22 { inner_yellow }
                    else { core_white };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // ── Center core: elliptical to match perspective ──
    blend_ellipse(img, cx, cy, core_rx + 1, core_ry + 1, mid_orange);
    blend_ellipse(img, cx, cy, core_rx, core_ry, inner_yellow);
    blend_ellipse(img, cx, cy, core_rx - 1, core_ry - 1, core_white);
    if frame < 4 {
        blend_ellipse(img, cx, cy, core_rx / 2, core_ry / 2, rgba(255, 255, 255, alpha));
    }

    // ── Rising heat/smoke wisps (small upward streaks above center) ──
    if frame >= 1 && frame <= 3 {
        let smoke_a = (90.0 * alpha_mult) as u8;
        let wisp_h = match frame { 1 => 3, 2 => 5, _ => 4 };
        for i in 0..3u32 {
            let wx = cx - 3 + (hash_pixel(i, frame, 777) % 7) as i32;
            let wy = cy - core_ry - 1;
            for dy in 0..wisp_h {
                let fade = smoke_a.saturating_sub((dy as u8) * 20);
                blend_pixel(img, wx, wy - dy, rgba(200, 180, 140, fade));
            }
        }
    }

    // ── Debris/spark particles ──
    let num_sparks: u32 = match frame {
        0 => 3,
        1 => 6,
        2 => 10,
        3 => 12,
        _ => 7,
    };
    for i in 0..num_sparks {
        // Horizontal scatter wider than vertical (perspective)
        let sx = cx + (hash_pixel(i, frame, 111) % (h_arm as u32 * 2 + 6)) as i32 - h_arm - 3;
        let v_range = (v_arm as u32 * 2 + 4).max(1);
        let sy = cy + (hash_pixel(frame, i, 222) % v_range) as i32 - v_arm - 2;
        let spark_a = (200.0 * alpha_mult) as u8;
        let spark_colors = [
            rgba(255, 255, 200, spark_a),
            rgba(255, 220, 80, spark_a),
            rgba(255, 160, 40, spark_a),
            rgba(220, 100, 20, spark_a),
        ];
        let sc = spark_colors[(hash_pixel(i, frame, 333) % 4) as usize];
        blend_pixel(img, sx, sy, sc);
        // Some sparks are 2px for more presence
        if hash_pixel(i, frame, 444) % 3 == 0 {
            blend_pixel(img, sx + 1, sy, sc);
        }
    }
}

// =========================================================================
// Powerups: 11 types in a row — 352x32 (each 32x32)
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

/// Powerup capsule with 2.5D box: black outline, visible top + front face, ground shadow
fn draw_powerup_capsule(img: &mut RgbaImage, ox: i32, oy: i32) {
    // Top face colors (4-tone)
    let top_highlight = rgb(255, 255, 255);
    let top_light = rgb(245, 245, 252);
    let top_base = rgb(230, 230, 240);
    let top_shadow = rgb(210, 210, 222);
    // Front face colors
    let front_top_c = rgb(200, 200, 215);
    let front_bot_c = rgb(165, 165, 182);

    let box_top: i32 = 4;
    let top_h: i32 = 14;
    let front_h: i32 = 8;
    let edge_y = box_top + top_h;

    // Ground shadow
    blend_ellipse(img, ox + 16, oy + 29, 10, 2, rgba(0, 0, 0, 50));

    // BLACK OUTLINE around entire capsule
    fill_rect(img, ox + 2, oy + box_top - 1, 28, (top_h + front_h + 2) as u32, BLACK);
    fill_rect(img, ox + 3, oy + box_top - 1, 26, (top_h + front_h + 2) as u32, BLACK);

    // Top face with 4-tone shading (upper-left light)
    for dy in 0..top_h {
        for dx in 0..24i32 {
            let px = ox + 4 + dx;
            let py = oy + box_top + dy;
            let nx = dx as f32 / 23.0;
            let ny = dy as f32 / (top_h - 1).max(1) as f32;
            let light_val = (1.0 - nx) * 0.5 + (1.0 - ny) * 0.5;
            let c = if light_val > 0.7 {
                top_highlight
            } else if light_val > 0.5 {
                top_light
            } else if light_val > 0.3 {
                top_base
            } else {
                top_shadow
            };
            set_pixel(img, px, py, c);
        }
    }
    // Extend sides
    for dy in 1..(top_h - 1) {
        set_pixel(img, ox + 3, oy + box_top + dy, top_shadow);
        set_pixel(img, ox + 28, oy + box_top + dy, top_shadow);
    }

    // Edge line between top and front
    fill_rect(img, ox + 3, oy + edge_y, 26, 1, rgb(50, 50, 60));

    // Front face with gradient
    for y in 0..front_h {
        let t = y as f32 / (front_h - 1).max(1) as f32;
        let c = mix_color(front_top_c, front_bot_c, t);
        fill_rect(img, ox + 4, oy + edge_y + 1 + y, 24, 1, c);
        if y > 0 && y < front_h - 1 {
            set_pixel(img, ox + 3, oy + edge_y + 1 + y, c);
        }
    }

    // Left highlight on front face
    for y in 0..front_h {
        blend_pixel(img, ox + 4, oy + edge_y + 1 + y, rgba(255, 255, 255, 40));
    }
    // Right shadow on front face
    for y in 0..front_h {
        blend_pixel(img, ox + 27, oy + edge_y + 1 + y, rgba(0, 0, 0, 30));
    }

    // Sparkle/shine effect on top face
    set_pixel(img, ox + 6, oy + box_top + 2, rgb(255, 255, 255));
    set_pixel(img, ox + 7, oy + box_top + 2, rgb(250, 250, 255));
}

fn draw_powerup_icon(img: &mut RgbaImage, ox: i32, oy: i32, kind: u32) {
    let cx = ox + 16;
    let cy = oy + 12;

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
    // Small bomb with outline and sphere shading
    draw_outlined_circle(img, cx - 1, cy + 1, 4, rgb(45, 45, 55));
    shade_sphere(img, cx - 1, cy + 1, 3,
        rgb(80, 80, 92), rgb(55, 55, 65), rgb(40, 40, 50), rgb(25, 25, 32));
    // Specular
    set_pixel(img, cx - 3, cy - 1, rgb(100, 100, 115));
    // Fuse
    set_pixel(img, cx - 1, cy - 3, rgb(140, 100, 50));
    set_pixel(img, cx, cy - 4, rgb(140, 100, 50));
    set_pixel(img, cx, cy - 5, rgb(255, 200, 50));

    // Red "+" sign
    let plus_c = rgb(255, 60, 60);
    fill_rect(img, cx + 3, cy - 3, 5, 1, plus_c);
    fill_rect(img, cx + 5, cy - 5, 1, 5, plus_c);
}

fn draw_powerup_fireup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // 3-layer flame: red tips, orange body, white core
    let red_tip = rgb(220, 50, 10);
    let orange = rgb(255, 150, 20);
    let yellow = rgb(255, 230, 80);
    let white_core = rgb(255, 255, 200);

    // Outer red flame shape
    fill_ellipse(img, cx, cy + 2, 5, 5, red_tip);
    fill_ellipse(img, cx - 1, cy - 2, 3, 4, red_tip);
    fill_ellipse(img, cx + 2, cy - 1, 2, 3, red_tip);
    // Orange middle
    fill_ellipse(img, cx, cy + 1, 3, 4, orange);
    fill_ellipse(img, cx, cy - 1, 2, 3, orange);
    // Yellow inner
    fill_ellipse(img, cx, cy + 2, 2, 2, yellow);
    // White core
    fill_ellipse(img, cx, cy + 1, 1, 2, white_core);
    set_pixel(img, cx, cy, rgb(255, 255, 255));

    // Tip
    set_pixel(img, cx, cy - 6, red_tip);
    set_pixel(img, cx, cy - 5, orange);
}

fn draw_powerup_speedup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Blue boot with shading and speed lines
    let boot_hi = rgb(100, 160, 255);
    let boot_c = rgb(60, 120, 220);
    let boot_dark = rgb(35, 80, 170);
    let sole = rgb(40, 35, 30);

    // Boot shaft (outlined)
    draw_outlined_rect(img, cx - 3, cy - 5, 5, 7, boot_c);
    // Shading on boot shaft
    set_pixel(img, cx - 3, cy - 5, boot_hi);
    set_pixel(img, cx - 3, cy - 4, boot_hi);
    set_pixel(img, cx + 1, cy - 1, boot_dark);
    set_pixel(img, cx + 1, cy, boot_dark);
    // Boot toe
    draw_outlined_rect(img, cx - 3, cy + 2, 9, 2, boot_c);
    set_pixel(img, cx + 4, cy + 2, boot_dark);
    set_pixel(img, cx + 5, cy + 2, boot_dark);
    // Sole
    fill_rect(img, cx - 4, cy + 4, 11, 2, BLACK);
    fill_rect(img, cx - 3, cy + 4, 10, 1, sole);

    // Speed lines (cyan)
    let line_c = rgb(100, 200, 255);
    fill_rect(img, cx - 9, cy - 2, 4, 1, line_c);
    fill_rect(img, cx - 10, cy + 1, 5, 1, line_c);
    fill_rect(img, cx - 8, cy + 4, 3, 1, line_c);
}

fn draw_powerup_shield(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Blue shield with 4-tone shading and white cross/star
    let shield_deep = rgb(40, 70, 170);
    let shield_shadow = rgb(70, 100, 200);
    let shield_light = rgb(110, 150, 240);
    let shield_hi = rgb(170, 200, 255);

    // Shield shape with outline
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
            set_pixel(img, cx + dx, cy + dy, BLACK);
        }
    }
    // Fill shield with shading
    for dy in -6i32..=6 {
        let half_w: i32 = if dy < -3 {
            5
        } else if dy < 0 {
            5
        } else if dy < 2 {
            5 - dy
        } else {
            (6 - dy).max(0)
        };
        for dx in -half_w..=half_w {
            let nx = dx as f32 / 5.0;
            let ny = dy as f32 / 6.0;
            let light_dot = -0.7 * nx + -0.7 * ny;
            let c = if light_dot > 0.4 {
                shield_hi
            } else if light_dot > 0.0 {
                shield_light
            } else if light_dot > -0.4 {
                shield_shadow
            } else {
                shield_deep
            };
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // White cross/star on shield
    set_pixel(img, cx, cy - 2, rgb(255, 255, 255));
    set_pixel(img, cx, cy - 1, rgb(255, 255, 255));
    set_pixel(img, cx - 1, cy, rgb(255, 255, 255));
    set_pixel(img, cx, cy, rgb(255, 255, 255));
    set_pixel(img, cx + 1, cy, rgb(255, 255, 255));
    set_pixel(img, cx, cy + 1, rgb(255, 255, 255));
}

fn draw_powerup_megabomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Large bomb with outline and sphere shading
    draw_outlined_circle(img, cx, cy, 6, rgb(50, 50, 60));
    shade_sphere(img, cx, cy, 5,
        rgb(85, 85, 98), rgb(60, 60, 70), rgb(45, 45, 55), rgb(28, 28, 35));
    // Specular
    set_pixel(img, cx - 3, cy - 3, rgb(110, 110, 125));
    set_pixel(img, cx - 2, cy - 3, rgb(100, 100, 115));

    // Fuse
    set_pixel(img, cx, cy - 6, rgb(140, 100, 50));
    set_pixel(img, cx + 1, cy - 7, rgb(255, 160, 30));
    set_pixel(img, cx, cy - 7, rgb(255, 200, 50));

    // "!" mark (yellow for visibility)
    let exc = rgb(255, 255, 80);
    fill_rect(img, cx - 1, cy - 3, 2, 4, exc);
    fill_rect(img, cx - 1, cy + 2, 2, 2, exc);
}

fn draw_powerup_ghost(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Semi-transparent ghost with black outline
    let ghost_outline = rgba(0, 0, 0, 180);
    let ghost_c = rgba(230, 230, 240, 190);
    let ghost_hi = rgba(255, 255, 255, 210);
    let ghost_shadow = rgba(180, 180, 200, 170);

    // Outline of ghost shape
    for dy in -7..-2 {
        for dx in -6..=6 {
            let ex = dx as f32 / 6.0;
            let ey = (dy + 7) as f32 / 5.0 - 1.0;
            if ex * ex + ey * ey <= 1.0 {
                blend_pixel(img, cx + dx, cy + dy, ghost_outline);
            }
        }
    }
    for dy in -2..=6 {
        for dx in -6..=6 {
            blend_pixel(img, cx + dx, cy + dy, ghost_outline);
        }
    }

    // Fill ghost body
    for dy in -6..-2 {
        for dx in -5..=5 {
            let ex = dx as f32 / 5.0;
            let ey = (dy + 6) as f32 / 4.0 - 1.0;
            if ex * ex + ey * ey <= 1.0 {
                let c = if dx < -1 && dy < -3 { ghost_hi } else if dx > 2 { ghost_shadow } else { ghost_c };
                blend_pixel(img, cx + dx, cy + dy, c);
            }
        }
    }
    for dy in -2..=5 {
        for dx in -5..=5 {
            let c = if dx < -2 { ghost_hi } else if dx > 2 { ghost_shadow } else { ghost_c };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // Wavy bottom edge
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

    // Eyes (dark with highlight)
    fill_rect(img, cx - 3, cy - 3, 2, 2, rgb(20, 20, 35));
    fill_rect(img, cx + 2, cy - 3, 2, 2, rgb(20, 20, 35));
    set_pixel(img, cx - 3, cy - 3, rgb(100, 100, 140));
    set_pixel(img, cx + 2, cy - 3, rgb(100, 100, 140));
}

fn draw_powerup_remotebomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Bomb with outlined sphere shading
    draw_outlined_circle(img, cx, cy + 1, 4, rgb(50, 50, 58));
    shade_sphere(img, cx, cy + 1, 3,
        rgb(80, 80, 92), rgb(55, 55, 65), rgb(40, 40, 50), rgb(25, 25, 32));
    // Specular
    set_pixel(img, cx - 2, cy - 1, rgb(95, 95, 108));

    // Red antenna (outlined)
    fill_rect(img, cx - 1, cy - 6, 3, 5, BLACK);
    fill_rect(img, cx, cy - 5, 1, 3, rgb(180, 180, 185));
    // Red tip
    set_pixel(img, cx - 1, cy - 6, rgb(255, 50, 50));
    set_pixel(img, cx, cy - 6, rgb(255, 50, 50));
    set_pixel(img, cx + 1, cy - 6, rgb(255, 50, 50));
    set_pixel(img, cx, cy - 7, rgb(255, 80, 80));

    // Signal waves
    let signal = rgb(255, 255, 100);
    let signal_fade = rgba(255, 255, 100, 140);
    set_pixel(img, cx + 3, cy - 5, signal);
    set_pixel(img, cx + 4, cy - 6, signal);
    set_pixel(img, cx - 3, cy - 5, signal);
    set_pixel(img, cx - 4, cy - 6, signal);
    set_pixel(img, cx + 5, cy - 4, signal_fade);
    set_pixel(img, cx - 5, cy - 4, signal_fade);
}

fn draw_powerup_blastpierce(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Gray wall (outlined, with shading)
    draw_outlined_rect(img, cx - 3, cy - 3, 7, 7, rgb(130, 130, 145));
    // Wall shading
    fill_rect(img, cx - 3, cy - 3, 7, 1, rgb(160, 160, 175));
    fill_rect(img, cx - 3, cy - 3, 1, 7, rgb(155, 155, 170));
    fill_rect(img, cx + 3, cy - 3, 1, 7, rgb(100, 100, 115));
    fill_rect(img, cx - 3, cy + 3, 7, 1, rgb(95, 95, 108));

    // Orange arrow piercing through (outlined)
    let arrow_c = rgb(255, 150, 30);
    let arrow_hi = rgb(255, 210, 90);
    fill_rect(img, cx - 9, cy - 2, 19, 1, BLACK);
    fill_rect(img, cx - 9, cy + 2, 19, 1, BLACK);
    fill_rect(img, cx - 9, cy - 1, 18, 3, arrow_c);
    fill_rect(img, cx - 9, cy - 1, 18, 1, arrow_hi);

    // Arrowhead
    set_pixel(img, cx + 9, cy - 2, arrow_c);
    set_pixel(img, cx + 9, cy + 2, arrow_c);
    set_pixel(img, cx + 10, cy - 1, arrow_c);
    set_pixel(img, cx + 10, cy + 1, arrow_c);
    set_pixel(img, cx + 10, cy, arrow_hi);

    // Crack marks on wall where arrow pierces
    set_pixel(img, cx - 4, cy - 1, rgb(80, 80, 90));
    set_pixel(img, cx - 4, cy, rgb(80, 80, 90));
    set_pixel(img, cx + 4, cy, rgb(80, 80, 90));
    set_pixel(img, cx + 4, cy + 1, rgb(80, 80, 90));
}

fn draw_powerup_bigplayer(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Green upward arrow/chevron with shading
    let arrow_c = rgb(60, 200, 60);
    let arrow_hi = rgb(120, 255, 120);
    let arrow_dark = rgb(30, 150, 30);

    // Arrow shaft (outlined)
    draw_outlined_rect(img, cx - 2, cy - 2, 5, 9, arrow_c);
    // Shading on shaft
    set_pixel(img, cx - 2, cy - 2, arrow_hi);
    set_pixel(img, cx - 2, cy - 1, arrow_hi);
    set_pixel(img, cx + 2, cy + 5, arrow_dark);
    set_pixel(img, cx + 2, cy + 4, arrow_dark);

    // Arrowhead (triangle pointing up)
    for dy in 0..5 {
        let half_w = 5 - dy;
        let row_y = cy - 3 - dy;
        // Outline first
        fill_rect(img, cx - half_w - 3, row_y, (half_w * 2 + 7) as u32, 1, BLACK);
        // Fill
        fill_rect(img, cx - half_w - 2, row_y, (half_w * 2 + 5) as u32, 1, arrow_c);
        // Left highlight
        set_pixel(img, cx - half_w - 2, row_y, arrow_hi);
        // Right shadow
        set_pixel(img, cx + half_w + 2, row_y, arrow_dark);
    }
    // Top outline pixel
    set_pixel(img, cx, cy - 8, BLACK);
}

fn draw_powerup_speedboost(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Cyan double lightning bolts with shading
    let bolt_c = rgb(80, 220, 255);
    let bolt_hi = rgb(180, 255, 255);
    let bolt_dark = rgb(30, 160, 200);

    let lx = cx - 4;
    draw_lightning_bolt(img, lx, cy - 7, bolt_c, bolt_hi, bolt_dark);
    let rx = cx + 3;
    draw_lightning_bolt(img, rx, cy - 7, bolt_c, bolt_hi, bolt_dark);
}

fn draw_lightning_bolt(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>, hi: Rgba<u8>, dark: Rgba<u8>) {
    // Top segment with outline
    fill_rect(img, x - 1, y - 1, 6, 4, BLACK);
    fill_rect(img, x, y, 4, 2, c);
    fill_rect(img, x, y, 4, 1, hi);

    // Middle connector
    fill_rect(img, x, y + 2, 5, 3, BLACK);
    fill_rect(img, x + 1, y + 2, 3, 2, c);

    // Wide middle segment
    fill_rect(img, x - 3, y + 3, 8, 4, BLACK);
    fill_rect(img, x - 2, y + 4, 6, 2, c);
    fill_rect(img, x - 2, y + 4, 6, 1, hi);

    // Lower connector
    fill_rect(img, x - 2, y + 5, 5, 4, BLACK);
    fill_rect(img, x - 1, y + 6, 3, 2, c);

    // Bottom tip
    fill_rect(img, x - 1, y + 7, 5, 4, BLACK);
    fill_rect(img, x, y + 8, 3, 2, c);
    fill_rect(img, x + 1, y + 10, 3, 3, BLACK);
    fill_rect(img, x + 1, y + 10, 2, 2, dark);
    set_pixel(img, x + 2, y + 12, dark);
}

fn draw_powerup_extralife(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Red heart with outline and white highlight
    let heart_c = rgb(230, 40, 70);
    let heart_hi = rgb(255, 130, 160);
    let heart_dark = rgb(170, 25, 50);
    let heart_deep = rgb(130, 15, 35);

    // Draw heart outline first (one px larger in black)
    // Top lobes outline
    fill_circle(img, cx - 3, cy - 2, 5, BLACK);
    fill_circle(img, cx + 3, cy - 2, 5, BLACK);
    for dy in 0..8 {
        let half_w: i32 = 7 - dy;
        if half_w >= 0 {
            fill_rect(img, cx - half_w - 1, cy + dy, (half_w * 2 + 3) as u32, 1, BLACK);
        }
    }

    // Fill heart with color and shading
    fill_circle(img, cx - 3, cy - 2, 4, heart_c);
    fill_circle(img, cx + 3, cy - 2, 4, heart_c);
    for dy in 0..7 {
        let half_w: i32 = 6 - dy;
        if half_w >= 0 {
            fill_rect(img, cx - half_w, cy + dy, (half_w * 2 + 1) as u32, 1, heart_c);
        }
    }

    // Highlight on upper-left lobe
    set_pixel(img, cx - 5, cy - 4, heart_hi);
    set_pixel(img, cx - 4, cy - 4, heart_hi);
    set_pixel(img, cx - 5, cy - 3, heart_hi);
    set_pixel(img, cx - 4, cy - 5, heart_hi);
    // White specular
    set_pixel(img, cx - 4, cy - 4, rgb(255, 255, 255));

    // Shadow on lower-right
    for dy in 4..7 {
        let half_w: i32 = 6 - dy;
        if half_w >= 0 {
            set_pixel(img, cx + half_w, cy + dy, heart_dark);
            if half_w > 0 {
                set_pixel(img, cx + half_w - 1, cy + dy, heart_deep);
            }
        }
    }
    // Shadow on right lobe
    set_pixel(img, cx + 5, cy - 1, heart_dark);
    set_pixel(img, cx + 6, cy - 2, heart_dark);
    set_pixel(img, cx + 5, cy, heart_deep);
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
