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

/// Render a sphere with physically-based lighting at position (cx, cy) with radii (rx, ry).
/// `base_color` is the sphere's material color.
/// `light_dir` is normalized (lx, ly, lz) pointing TOWARD the light.
/// `roughness` controls specular spread (0.0 = mirror, 1.0 = matte).
/// `metallic` controls how much the specular reflects the base color vs white.
/// `glow_color` is an optional inner glow color (for magical/energy items).
/// `opacity` is overall sphere transparency (255 = opaque glass, 180 = translucent).
fn pbr_sphere(
    img: &mut RgbaImage,
    cx: i32, cy: i32,
    rx: i32, ry: i32,
    base_color: (u8, u8, u8),
    light_dir: (f32, f32, f32),
    roughness: f32,
    metallic: f32,
    glow_color: Option<(u8, u8, u8)>,
    opacity: u8,
) {
    if rx <= 0 || ry <= 0 { return; }
    let rxf = rx as f32;
    let ryf = ry as f32;
    let ambient = 0.15_f32;

    // Normalize light_dir just in case
    let llen = (light_dir.0 * light_dir.0 + light_dir.1 * light_dir.1 + light_dir.2 * light_dir.2).sqrt().max(0.001);
    let ld = (light_dir.0 / llen, light_dir.1 / llen, light_dir.2 / llen);

    for dy in -(ry + 2)..=(ry + 2) {
        for dx in -(rx + 2)..=(rx + 2) {
            let nx = dx as f32 / rxf;
            let ny = dy as f32 / ryf;
            let r_sq = nx * nx + ny * ny;
            if r_sq > 1.15 { continue; }

            // Anti-aliased edge
            let edge_alpha = if r_sq > 1.0 {
                let d = r_sq.sqrt();
                let aa = ((1.07 - d) / 0.07).clamp(0.0, 1.0);
                if aa <= 0.0 { continue; }
                aa
            } else {
                1.0
            };

            let nz_sq = (1.0 - (nx * nx + ny * ny).min(1.0)).max(0.0);
            let nz = nz_sq.sqrt();

            // 1. Diffuse (Lambert)
            let n_dot_l = (nx * ld.0 + ny * ld.1 + nz * ld.2).max(0.0);
            let diffuse = n_dot_l;

            // 2. Specular (Blinn-Phong)
            // view_dir = (0, 0, 1)
            let hx = ld.0;
            let hy = ld.1;
            let hz = ld.2 + 1.0;
            let h_len = (hx * hx + hy * hy + hz * hz).sqrt().max(0.001);
            let hx = hx / h_len;
            let hy = hy / h_len;
            let hz = hz / h_len;
            let spec_angle = (nx * hx + ny * hy + nz * hz).max(0.0);
            let spec_power = 2.0 + (1.0 - roughness) * 60.0;
            let specular = spec_angle.powf(spec_power);

            // 3. Fresnel (rim light)
            let fresnel = (1.0 - nz).powi(3) * 0.5;

            // 4. Final color calculation
            let br = base_color.0 as f32 / 255.0;
            let bg = base_color.1 as f32 / 255.0;
            let bb = base_color.2 as f32 / 255.0;

            // Base lit color
            let light_factor = ambient + diffuse * 0.7;
            let mut fr = br * light_factor;
            let mut fg = bg * light_factor;
            let mut fb = bb * light_factor;

            // Specular color: metallic uses base_color, dielectric uses white
            if metallic > 0.5 {
                fr += br * specular;
                fg += bg * specular;
                fb += bb * specular;
            } else {
                fr += specular;
                fg += specular;
                fb += specular;
            }

            // Rim / fresnel
            let rim_r = (br * 0.5 + 0.5) * fresnel;
            let rim_g = (bg * 0.5 + 0.5) * fresnel;
            let rim_b = (bb * 0.5 + 0.5) * fresnel;
            fr += rim_r;
            fg += rim_g;
            fb += rim_b;

            // Inner glow
            if let Some(gc) = glow_color {
                let dist = r_sq.sqrt().min(1.0);
                let glow_strength = (1.0 - dist) * 0.3;
                fr += (gc.0 as f32 / 255.0) * glow_strength;
                fg += (gc.1 as f32 / 255.0) * glow_strength;
                fb += (gc.2 as f32 / 255.0) * glow_strength;
            }

            // Clamp and convert
            let out_r = (fr * 255.0).clamp(0.0, 255.0) as u8;
            let out_g = (fg * 255.0).clamp(0.0, 255.0) as u8;
            let out_b = (fb * 255.0).clamp(0.0, 255.0) as u8;
            let out_a = (opacity as f32 * edge_alpha).clamp(0.0, 255.0) as u8;

            blend_pixel(img, cx + dx, cy + dy, rgba(out_r, out_g, out_b, out_a));
        }
    }

    // Ground reflection: below the sphere, draw a faded vertically-flipped version
    for rel_dy in 1..=3_i32 {
        for dx in -rx..=rx {
            let src_x = cx + dx;
            let src_y = cy + ry - rel_dy;
            let dst_y = cy + ry + rel_dy + 1;
            if src_x >= 0 && src_x < img.width() as i32 && src_y >= 0 && src_y < img.height() as i32
                && dst_y >= 0 && dst_y < img.height() as i32
            {
                let p = img.get_pixel(src_x as u32, src_y as u32);
                let fade = (40_i32 - rel_dy * 10).max(0) as u8;
                if fade > 0 && p[3] > 0 {
                    blend_pixel(img, src_x, dst_y, rgba(p[0], p[1], p[2], fade));
                }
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
        // White sneaker stripe
        blend_pixel(img, sx + 1, sy, rgba(255, 255, 255, 100));
        blend_pixel(img, sx + 2, sy, rgba(255, 255, 255, 80));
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

    // Collar/neck shadow (darker where head shadow falls on body)
    for dx in -5i32..=5 {
        blend_pixel(img, cx + dx, body_top, rgba(0, 0, 0, 50));
        blend_pixel(img, cx + dx, body_top + 1, rgba(0, 0, 0, 25));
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
    // Belt buckle (3x2 metallic square with highlight, visible in front+side)
    let buckle_base = rgb(210, 200, 160);
    let buckle_hi = rgb(245, 240, 220);
    let buckle_shadow = rgb(170, 160, 125);
    // Buckle outline (blended dark border)
    for bdy in 0..4 {
        for bdx in 0..5 {
            blend_pixel(img, cx - 2 + bdx, belt_y + 1 + bdy, rgba(0, 0, 0, 80));
        }
    }
    // Buckle fill (3 wide x 2 tall, centered)
    fill_rect(img, cx - 1, belt_y + 2, 3, 2, buckle_base);
    // Highlight on top row
    set_pixel(img, cx - 1, belt_y + 2, buckle_hi);
    set_pixel(img, cx, belt_y + 2, buckle_hi);
    // Shadow on bottom row
    set_pixel(img, cx, belt_y + 3, buckle_shadow);
    set_pixel(img, cx + 1, belt_y + 3, buckle_shadow);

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
        // Hand (round filled circle, skin colored with shading)
        let hx = ax + arm_w / 2;
        let hy = ay + arm_len;
        fill_circle(img, hx, hy, 3, rgb(0, 0, 0)); // outline
        fill_circle(img, hx, hy, 2, skin_mid);
        // Highlight upper-left
        set_pixel(img, hx - 1, hy - 1, skin_light);
        set_pixel(img, hx, hy - 1, skin_light);
        // Shadow lower-right
        set_pixel(img, hx + 1, hy + 1, skin_shadow);
        set_pixel(img, hx, hy + 1, skin_shadow);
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

    // Colored tip ball (radius 2 for visibility, with mini shading)
    let tip_stops = [accent_light, accent_light, accent, accent_dark, darken_color(accent_dark, 20)];
    // Outline the tip
    aa_circle_outline(img, cx, tip_cy, 3, 1.0);
    // Fill with gradient sphere
    smooth_sphere(img, cx, tip_cy, 2, &tip_stops);
    // Mini specular dot on tip
    blend_pixel(img, cx - 1, tip_cy - 1, rgba(255, 255, 255, 180));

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

            // Eyebrows (1px dark lines above each eye)
            blend_pixel(img, cx - 4, eye_y - 2, rgba(60, 50, 40, 180));
            blend_pixel(img, cx - 3, eye_y - 2, rgba(60, 50, 40, 200));
            blend_pixel(img, cx - 2, eye_y - 2, rgba(60, 50, 40, 160));
            blend_pixel(img, cx + 2, eye_y - 2, rgba(60, 50, 40, 160));
            blend_pixel(img, cx + 3, eye_y - 2, rgba(60, 50, 40, 200));
            blend_pixel(img, cx + 4, eye_y - 2, rgba(60, 50, 40, 180));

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
            // Eyebrow (1px dark line above eye)
            blend_pixel(img, cx - 5, eye_y - 2, rgba(60, 50, 40, 180));
            blend_pixel(img, cx - 4, eye_y - 2, rgba(60, 50, 40, 200));
            blend_pixel(img, cx - 3, eye_y - 2, rgba(60, 50, 40, 160));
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
            // Eyebrow (1px dark line above eye)
            blend_pixel(img, cx + 3, eye_y - 2, rgba(60, 50, 40, 160));
            blend_pixel(img, cx + 4, eye_y - 2, rgba(60, 50, 40, 200));
            blend_pixel(img, cx + 5, eye_y - 2, rgba(60, 50, 40, 180));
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

/// 3/4 perspective bomb: ellipsoidal body (wider than tall), visible top
/// surface highlight, ground contact shadow, cross ridges, animated spark.
fn draw_bomb_frame(img: &mut RgbaImage, ox: i32, oy: i32, frame: u32) {
    let cx = ox + 16;
    let cy = oy + 17;

    // Pulse radii: rx (horizontal), ry (vertical, compressed ~70%)
    let (rx, ry): (i32, i32) = match frame {
        0 => (10, 7),
        1 => (11, 8),
        _ => (12, 8),
    };

    // ── Ground contact shadow (flat on ground, very wide) ──
    blend_ellipse(img, cx, cy + ry + 3, rx + 2, 3, rgba(0, 0, 0, 60));
    blend_ellipse(img, cx, cy + ry + 2, rx, 2, rgba(0, 0, 0, 40));

    // ── Black outline (elliptical) ──
    fill_ellipse(img, cx, cy, rx + 1, ry + 1, BLACK);

    // ── Per-pixel ellipsoidal shading (smooth gradient, not 4-zone) ──
    let stops = [
        rgb(95, 95, 108),   // highlight (upper-left lit area)
        rgb(65, 65, 75),    // light
        rgb(42, 42, 50),    // mid
        rgb(25, 25, 30),    // shadow
        rgb(10, 10, 14),    // deep shadow (lower-right)
    ];
    // Light source direction: upper-left
    let lx = cx as f32 - rx as f32 * 0.35;
    let ly = cy as f32 - ry as f32 * 0.45;
    let max_dist = ((rx * 2) as f32).hypot((ry * 2) as f32);

    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let nx = dx as f32 / rx as f32;
            let ny = dy as f32 / ry as f32;
            if nx * nx + ny * ny > 1.0 { continue; }
            let px = (cx + dx) as f32;
            let py = (cy + dy) as f32;
            let dist = ((px - lx).powi(2) + (py - ly).powi(2)).sqrt();
            let t = (dist / max_dist).clamp(0.0, 1.0);
            let c = multi_lerp(t, &stops);
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // ── Top surface highlight: flattened ellipse near top of bomb ──
    // Shows you're looking down at the bomb from above
    let top_cy = cy - ry / 3;
    let top_rx = rx * 2 / 3;
    let top_ry = ry / 3;
    for dy in -top_ry..=top_ry {
        for dx in -top_rx..=top_rx {
            let nx = dx as f32 / top_rx.max(1) as f32;
            let ny = dy as f32 / top_ry.max(1) as f32;
            let d = nx * nx + ny * ny;
            if d > 1.0 { continue; }
            let alpha = ((1.0 - d) * 35.0) as u8;
            blend_pixel(img, cx + dx, top_cy + dy, rgba(180, 180, 200, alpha));
        }
    }

    // ── Specular highlight (bright spot upper-left) ──
    let spec_x = cx - rx / 3;
    let spec_y = cy - ry / 3;
    blend_pixel(img, spec_x, spec_y, rgba(180, 180, 200, 200));
    blend_pixel(img, spec_x + 1, spec_y, rgba(160, 160, 180, 160));
    blend_pixel(img, spec_x, spec_y + 1, rgba(150, 150, 170, 140));
    blend_pixel(img, spec_x - 1, spec_y, rgba(140, 140, 160, 100));
    blend_pixel(img, spec_x, spec_y - 1, rgba(170, 170, 190, 120));

    // ── Cross ridges (elliptical, subtle) ──
    let ridge_hi = rgba(70, 70, 82, 180);
    let ridge_lo = rgba(30, 30, 36, 180);
    // Horizontal ridge
    for dx in -(rx - 2)..=(rx - 2) {
        let nx = dx as f32 / rx as f32;
        if nx * nx > 0.95 { continue; }
        let c = if dx < 0 { ridge_hi } else { ridge_lo };
        blend_pixel(img, cx + dx, cy, c);
        blend_pixel(img, cx + dx, cy - 1, rgba(c[0], c[1], c[2], c[3] / 3));
    }
    // Vertical ridge (shorter due to perspective)
    for dy in -(ry - 2)..=(ry - 2) {
        let ny = dy as f32 / ry as f32;
        if ny * ny > 0.95 { continue; }
        let c = if dy < 0 { ridge_hi } else { ridge_lo };
        blend_pixel(img, cx, cy + dy, c);
        blend_pixel(img, cx - 1, cy + dy, rgba(c[0], c[1], c[2], c[3] / 3));
    }

    // ── Bottom rim (ground contact — darker line at bottom of ellipse) ──
    for dx in -(rx - 3)..=(rx - 3) {
        let nx = dx as f32 / rx as f32;
        if nx * nx > 0.8 { continue; }
        blend_pixel(img, cx + dx, cy + ry - 1, rgba(0, 0, 0, 50));
        blend_pixel(img, cx + dx, cy + ry, rgba(0, 0, 0, 30));
    }

    // ── Fuse (from top of bomb, angled slightly right) ──
    let fuse_base_y = cy - ry + 1;
    let fuse_c = rgb(155, 115, 60);
    let fuse_dark = rgb(115, 85, 45);
    set_pixel(img, cx, fuse_base_y, fuse_c);
    set_pixel(img, cx, fuse_base_y - 1, fuse_c);
    set_pixel(img, cx + 1, fuse_base_y - 1, fuse_dark);
    set_pixel(img, cx + 1, fuse_base_y - 2, fuse_dark);

    // ── Animated spark at fuse tip ──
    let sx = cx + 1;
    let sy = fuse_base_y - 3;
    let (s1, s2, s3, s4) = match frame {
        0 => (rgb(255, 240, 60), rgb(255, 210, 30), rgb(255, 255, 140), rgb(255, 190, 20)),
        1 => (rgb(255, 170, 35), rgb(255, 210, 60), rgb(255, 150, 20), rgb(255, 130, 10)),
        _ => (rgb(255, 255, 210), rgb(255, 245, 160), rgb(255, 255, 255), rgb(255, 230, 110)),
    };
    set_pixel(img, sx, sy, s1);
    set_pixel(img, sx + 1, sy, s2);
    set_pixel(img, sx, sy - 1, s3);
    set_pixel(img, sx - 1, sy, s4);
    // Glow around spark
    blend_pixel(img, sx + 1, sy - 1, rgba(255, 200, 50, 80));
    blend_pixel(img, sx - 1, sy - 1, rgba(255, 200, 50, 60));
    blend_pixel(img, sx, sy + 1, rgba(255, 180, 30, 40));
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

/// Volumetric 3D fireball explosion with layered radial gradient,
/// ground scorch, rising smoke, flying debris, and hot sparks.
fn draw_explosion_frame(img: &mut RgbaImage, ox: i32, oy: i32, frame: u32) {
    let cx = ox + 16;
    let cy = oy + 17; // slightly below center — ground-hugging

    // Per-frame parameters: (fire_rx, fire_ry, core_r, alpha_mult, smoke_intensity)
    let (fire_rx, fire_ry, core_r, alpha_mult, smoke_int): (f32, f32, f32, f32, f32) = match frame {
        0 => (6.0, 4.0, 4.0, 1.0, 0.0),
        1 => (10.0, 6.5, 6.0, 1.0, 0.2),
        2 => (14.0, 9.0, 7.0, 0.95, 0.5),
        3 => (14.5, 9.5, 5.5, 0.65, 0.8),
        _ => (13.0, 8.0, 3.5, 0.35, 1.0),
    };

    // Color palette
    let core_white = rgba(255, 255, 240, 255);
    let yellow_plasma = rgba(255, 230, 60, 255);
    let orange_fire = rgba(255, 150, 20, 255);
    let red_outer = rgba(220, 50, 0, 255);
    let dark_red = rgba(140, 25, 0, 255);
    let scorch_c = rgba(40, 30, 20, (120.0 * alpha_mult) as u8);
    // ── Layer 1: Ground scorch ellipse (dark, flat on ground) ──
    if frame >= 1 {
        let scorch_rx = (fire_rx * 1.1) as i32;
        let scorch_ry = (fire_ry * 0.35) as i32;
        let scorch_cy = cy + (fire_ry * 0.5) as i32 + 2;
        blend_ellipse(img, cx, scorch_cy, scorch_rx + 2, scorch_ry + 1, rgba(20, 15, 10, (60.0 * alpha_mult) as u8));
        blend_ellipse(img, cx, scorch_cy, scorch_rx, scorch_ry, scorch_c);
    }

    // ── Layer 2: Outer fire ring (dark red/orange, semi-transparent) ──
    {
        let ring_rx = fire_rx + 2.0;
        let ring_ry = fire_ry + 1.0;
        let inner_rx = fire_rx * 0.55;
        let inner_ry = fire_ry * 0.55;
        for dy in -(ring_ry as i32 + 1)..=(ring_ry as i32 + 1) {
            for dx in -(ring_rx as i32 + 1)..=(ring_rx as i32 + 1) {
                let ex = dx as f32 / ring_rx;
                let ey = dy as f32 / ring_ry;
                let d_outer = (ex * ex + ey * ey).sqrt();
                if d_outer > 1.0 { continue; }
                let ix = dx as f32 / inner_rx;
                let iy = dy as f32 / inner_ry;
                let d_inner = (ix * ix + iy * iy).sqrt();
                if d_inner < 1.0 { continue; }
                // In the ring zone
                let ring_t = (d_outer - 0.5).clamp(0.0, 1.0);
                let c = mix_color(dark_red, rgba(140, 25, 0, 0), ring_t);
                let final_a = (c[3] as f32 * alpha_mult * 0.6) as u8;
                blend_pixel(img, cx + dx, cy + dy, rgba(c[0], c[1], c[2], final_a));
            }
        }
    }

    // ── Layer 3+4: Per-pixel radial gradient fireball (core->yellow->orange->red->transparent) ──
    {
        let stops = [core_white, yellow_plasma, orange_fire, red_outer, rgba(140, 25, 0, 0)];
        for dy in -(fire_ry as i32 + 1)..=(fire_ry as i32 + 1) {
            for dx in -(fire_rx as i32 + 1)..=(fire_rx as i32 + 1) {
                let ex = dx as f32 / fire_rx;
                let ey = dy as f32 / fire_ry;
                let d = (ex * ex + ey * ey).sqrt();
                if d > 1.05 { continue; }

                // Noise-based distortion for organic fire shape
                let noise = (hash_pixel((cx + dx) as u32, (cy + dy) as u32, frame * 7 + 53) % 100) as f32 / 100.0;
                let d_noisy = d + (noise - 0.5) * 0.15;
                let t = d_noisy.clamp(0.0, 1.0);

                let mut c = multi_lerp(t, &stops);

                // Edge anti-alias
                if d > 0.92 {
                    let edge_fade = ((1.05 - d) / 0.13).clamp(0.0, 1.0);
                    c[3] = (c[3] as f32 * edge_fade) as u8;
                }

                // Apply frame alpha
                c[3] = (c[3] as f32 * alpha_mult) as u8;

                if c[3] > 0 {
                    blend_pixel(img, cx + dx, cy + dy, c);
                }
            }
        }
    }

    // ── Layer 4b: Inner plasma core (extra bright center, additive feel) ──
    if frame < 4 {
        let cr = core_r;
        let cr_ry = cr * 0.6;
        for dy in -(cr_ry as i32 + 1)..=(cr_ry as i32 + 1) {
            for dx in -(cr as i32 + 1)..=(cr as i32 + 1) {
                let ex = dx as f32 / cr;
                let ey = dy as f32 / cr_ry;
                let d = (ex * ex + ey * ey).sqrt();
                if d > 1.0 { continue; }
                let bright = (1.0 - d).clamp(0.0, 1.0);
                let a = (bright * 255.0 * alpha_mult * 0.8) as u8;
                blend_pixel(img, cx + dx, cy + dy, rgba(255, 255, (200.0 + bright * 55.0) as u8, a));
            }
        }
    }

    // ── Layer 5: Rising smoke/heat wisps ──
    if smoke_int > 0.0 {
        let num_wisps: u32 = match frame {
            1 => 2,
            2 => 3,
            3 => 4,
            _ => 3,
        };
        for i in 0..num_wisps {
            let wx = cx - 5 + (hash_pixel(i, frame, 777) % 11) as i32;
            let base_y = cy - (fire_ry * 0.4) as i32;
            let wisp_len: i32 = 3 + (hash_pixel(i, frame, 888) % 5) as i32;
            for dy in 0..wisp_len {
                let fade_t = dy as f32 / wisp_len as f32;
                let a = ((1.0 - fade_t) * smoke_int * alpha_mult * 130.0) as u8;
                let gray = 60 + (hash_pixel(i, dy as u32, 999) % 30) as u8;
                blend_pixel(img, wx, base_y - dy, rgba(gray, gray - 10, gray - 20, a));
                // Wider wisps at base
                if dy < wisp_len / 2 {
                    blend_pixel(img, wx + 1, base_y - dy, rgba(gray, gray - 10, gray - 20, a / 2));
                }
            }
        }
    }

    // ── Layer 6: Flying debris particles ──
    let num_debris: u32 = match frame {
        0 => 2,
        1 => 5,
        2 => 9,
        3 => 8,
        _ => 4,
    };
    for i in 0..num_debris {
        let angle_seed = hash_pixel(i, frame, 111);
        let dist_seed = hash_pixel(frame, i, 222);
        // Spread more horizontally than vertically
        let dx = (angle_seed % (fire_rx as u32 * 2 + 10)) as i32 - fire_rx as i32 - 5;
        let v_range = (fire_ry as u32 * 2 + 6).max(1);
        let dy = (dist_seed % v_range) as i32 - fire_ry as i32 - 3;
        let debris_a = (220.0 * alpha_mult) as u8;
        let debris_colors = [
            rgba(255, 200, 50, debris_a),
            rgba(255, 160, 20, debris_a),
            rgba(255, 120, 10, debris_a),
            rgba(200, 80, 10, debris_a),
        ];
        let dc = debris_colors[(hash_pixel(i, frame, 333) % 4) as usize];
        blend_pixel(img, cx + dx, cy + dy, dc);
        // Make some debris 2-3px clusters
        if hash_pixel(i, frame, 444) % 3 == 0 {
            blend_pixel(img, cx + dx + 1, cy + dy, dc);
        }
        if hash_pixel(i, frame, 555) % 4 == 0 {
            blend_pixel(img, cx + dx, cy + dy - 1, rgba(dc[0], dc[1], dc[2], debris_a / 2));
        }
    }

    // ── Layer 7: Hot sparks (tiny 1px bright dots) ──
    let num_sparks: u32 = match frame {
        0 => 4,
        1 => 8,
        2 => 14,
        3 => 10,
        _ => 5,
    };
    for i in 0..num_sparks {
        let sx = cx + (hash_pixel(i * 3, frame, 600) % 28) as i32 - 14;
        let sy = cy + (hash_pixel(frame, i * 3, 601) % 22) as i32 - 13;
        let spark_a = (240.0 * alpha_mult) as u8;
        let sc = if hash_pixel(i, frame, 602) % 3 == 0 {
            rgba(255, 255, 255, spark_a) // white-hot
        } else {
            rgba(255, 255, 180, spark_a) // bright yellow
        };
        blend_pixel(img, sx, sy, sc);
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

/// Powerup capsule: PBR glass sphere with ground shadow and reflections
fn draw_powerup_capsule(img: &mut RgbaImage, ox: i32, oy: i32) {
    let cx = ox + 16;
    let cy = oy + 14;
    let rx = 11;
    let ry = 10;

    // Soft ground shadow
    blend_ellipse(img, cx, cy + ry + 3, rx + 2, 3, rgba(0, 0, 0, 50));

    // Glass sphere with blue-white tint (PBR lit)
    pbr_sphere(img, cx, cy, rx, ry,
        (200, 210, 230),           // cool glass color
        (-0.45, -0.55, 0.7),      // upper-left light
        0.15,                      // very smooth/glossy
        0.1,                       // non-metallic (glass)
        Some((220, 230, 255)),     // subtle inner glow
        220,                       // slightly translucent
    );

    // Anti-aliased black outline
    aa_circle_outline(img, cx, cy, rx.max(ry), 1.2);

    // Sparkle particles
    blend_pixel(img, cx - 5, cy - 7, rgba(255, 255, 255, 200));
    blend_pixel(img, cx + 6, cy - 3, rgba(255, 255, 255, 160));
    blend_pixel(img, cx + 3, cy - 8, rgba(255, 255, 255, 140));
}

fn draw_powerup_icon(img: &mut RgbaImage, ox: i32, oy: i32, kind: u32) {
    let cx = ox + 16;
    let cy = oy + 14;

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
    // Black bomb silhouette (r=5) centered in sphere
    let bomb_cx = cx - 1;
    let bomb_cy = cy + 1;
    // Outline
    fill_circle(img, bomb_cx, bomb_cy, 6, BLACK);
    // Dark bomb body with shading
    let bomb_stops = [
        rgb(100, 100, 115),
        rgb(65, 65, 78),
        rgb(42, 42, 52),
        rgb(28, 28, 35),
        rgb(15, 15, 20),
    ];
    smooth_sphere(img, bomb_cx, bomb_cy, 5, &bomb_stops);

    // Fuse stem
    set_pixel(img, bomb_cx, bomb_cy - 6, rgb(155, 115, 60));
    set_pixel(img, bomb_cx + 1, bomb_cy - 7, rgb(140, 100, 50));
    // Spark
    blend_pixel(img, bomb_cx + 1, bomb_cy - 8, rgba(255, 230, 80, 240));
    blend_pixel(img, bomb_cx + 2, bomb_cy - 8, rgba(255, 200, 40, 160));

    // Red "+" symbol (larger, with outline)
    let plus_c = rgb(255, 60, 60);
    let plus_hi = rgb(255, 120, 120);
    // Vertical bar
    fill_rect(img, cx + 4, cy - 4, 3, 7, BLACK);
    fill_rect(img, cx + 4, cy - 3, 3, 5, plus_c);
    set_pixel(img, cx + 5, cy - 3, plus_hi);
    // Horizontal bar
    fill_rect(img, cx + 2, cy - 2, 7, 3, BLACK);
    fill_rect(img, cx + 3, cy - 1, 5, 1, plus_c);
    fill_rect(img, cx + 3, cy - 2, 5, 1, plus_hi);
    fill_rect(img, cx + 3, cy, 5, 1, darken_color(plus_c, 40));
}

fn draw_powerup_fireup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Multi-layered flame: outer red tips, orange middle, yellow core, white center
    let flame_cx = cx as f32;
    let flame_cy = (cy + 1) as f32;
    let flame_rx = 6.0_f32;
    let flame_ry = 9.0_f32;

    // Black outline pass
    for dy in -9i32..=5 {
        for dx in -7i32..=7 {
            let px = cx + dx;
            let py = cy + dy;
            let fx = (px as f32 - flame_cx) / (flame_rx + 1.0);
            let fy = (py as f32 - flame_cy) / (flame_ry + 1.0);
            let shape_factor = 1.0 + fy * 0.35;
            let d = (fx * fx * shape_factor.max(0.3) + fy * fy).sqrt();
            if d <= 1.05 && d > 0.75 {
                set_pixel(img, px, py, BLACK);
            }
        }
    }

    let stops = [
        rgb(255, 255, 245),  // white-hot core
        rgb(255, 240, 80),   // bright yellow
        rgb(255, 170, 30),   // orange
        rgb(230, 60, 15),    // red
        rgba(160, 25, 0, 0), // transparent
    ];

    for dy in -9i32..=5 {
        for dx in -6i32..=6 {
            let px = cx + dx;
            let py = cy + dy;
            let fx = (px as f32 - flame_cx) / flame_rx;
            let fy = (py as f32 - flame_cy) / flame_ry;
            let shape_factor = 1.0 + fy * 0.35;
            let d = (fx * fx * shape_factor.max(0.3) + fy * fy).sqrt();
            if d > 1.0 { continue; }

            let noise = (hash_pixel(px as u32, py as u32, 42) % 80) as f32 / 400.0;
            let t = (d + noise).clamp(0.0, 1.0);
            let mut c = multi_lerp(t, &stops);

            if d > 0.85 {
                let fade = ((1.0 - d) / 0.15).clamp(0.0, 1.0);
                c[3] = (c[3] as f32 * fade) as u8;
            }
            if c[3] > 0 {
                blend_pixel(img, px, py, c);
            }
        }
    }

    // White center dot
    blend_pixel(img, cx, cy, rgba(255, 255, 255, 220));
    blend_pixel(img, cx, cy - 1, rgba(255, 255, 240, 180));

    // Flame tip flickers
    blend_pixel(img, cx, cy - 8, rgba(255, 120, 10, 200));
    blend_pixel(img, cx - 1, cy - 9, rgba(230, 55, 10, 140));
    blend_pixel(img, cx + 1, cy - 7, rgba(255, 90, 0, 160));
}

fn draw_powerup_speedup(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Running boot/shoe shape with cyan speed lines trailing behind
    let boot_hi = rgb(130, 180, 255);
    let boot_c = rgb(70, 135, 235);
    let boot_dark = rgb(40, 85, 175);
    let sole_c = rgb(55, 50, 42);

    // Boot shaft outline + fill (cylindrical shading)
    fill_rect(img, cx - 3, cy - 6, 7, 9, BLACK);
    shade_rect_cylinder(img, cx - 2, cy - 5, 5, 7, boot_hi, boot_c, boot_dark);
    // Top rim highlight
    fill_rect(img, cx - 2, cy - 5, 5, 1, lighten_color(boot_hi, 25));

    // Boot toe (wider, forward-facing)
    fill_rect(img, cx - 3, cy + 2, 10, 4, BLACK);
    fill_rect(img, cx - 2, cy + 2, 8, 3, boot_c);
    fill_rect(img, cx - 2, cy + 2, 8, 1, boot_hi);
    fill_rect(img, cx + 4, cy + 3, 2, 2, boot_dark);

    // Sole
    fill_rect(img, cx - 3, cy + 5, 10, 2, BLACK);
    fill_rect(img, cx - 2, cy + 5, 8, 1, sole_c);
    // Tread marks
    for i in 0..3 {
        set_pixel(img, cx - 1 + i * 3, cy + 5, darken_color(sole_c, 20));
    }

    // Speed lines trailing behind (cyan, glowing)
    let line_c = rgba(100, 225, 255, 220);
    let line_mid = rgba(80, 200, 255, 160);
    let line_fade = rgba(60, 180, 255, 100);
    // Three lines at different heights
    for dx in 0..4 { blend_pixel(img, cx - 8 + dx, cy - 3, line_c); }
    for dx in 0..3 { blend_pixel(img, cx - 11 + dx, cy - 3, line_fade); }
    for dx in 0..5 { blend_pixel(img, cx - 9 + dx, cy + 1, line_mid); }
    for dx in 0..3 { blend_pixel(img, cx - 12 + dx, cy + 1, line_fade); }
    for dx in 0..3 { blend_pixel(img, cx - 7 + dx, cy + 4, line_fade); }
}

fn draw_powerup_shield(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Kite-shaped shield with metallic blue gradient and white star emblem
    let shield_hi = rgb(185, 215, 255);
    let shield_light = rgb(125, 165, 248);
    let shield_mid = rgb(85, 120, 215);
    let shield_shadow = rgb(55, 85, 185);
    let shield_deep = rgb(35, 60, 145);

    // Kite shield shape: half-width for each row
    let shield_shape = |dy: i32| -> i32 {
        if dy < -6 { 5 }
        else if dy < -3 { 7 }
        else if dy < 0 { 7 }
        else if dy < 3 { 7 - dy }
        else if dy < 7 { (8 - dy).max(1) }
        else if dy == 7 { 1 }
        else { 0 }
    };

    // Black outline
    for dy in -8i32..=8 {
        let hw = shield_shape(dy) + 1;
        if hw > 0 {
            for dx in -hw..=hw {
                set_pixel(img, cx + dx, cy + dy, BLACK);
            }
        }
    }

    // Fill with metallic gradient shading
    for dy in -7i32..=7 {
        let hw = shield_shape(dy);
        if hw <= 0 { continue; }
        for dx in -hw..=hw {
            let nx = dx as f32 / hw.max(1) as f32;
            let ny = dy as f32 / 7.0;
            let light_dot = -0.6 * nx + -0.6 * ny;
            let c = if light_dot > 0.5 {
                shield_hi
            } else if light_dot > 0.15 {
                mix_color(shield_light, shield_hi, (light_dot - 0.15) / 0.35)
            } else if light_dot > -0.15 {
                mix_color(shield_mid, shield_light, (light_dot + 0.15) / 0.3)
            } else if light_dot > -0.45 {
                mix_color(shield_shadow, shield_mid, (light_dot + 0.45) / 0.3)
            } else {
                shield_deep
            };
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // White star/cross emblem (centered)
    let emblem = rgb(255, 255, 255);
    let emblem_shadow = rgba(200, 210, 240, 200);
    // Vertical bar
    fill_rect(img, cx - 1, cy - 3, 3, 6, emblem);
    // Horizontal bar
    fill_rect(img, cx - 3, cy - 1, 7, 3, emblem);
    // Shadow on emblem lower-right
    set_pixel(img, cx + 1, cy + 2, emblem_shadow);
    set_pixel(img, cx + 3, cy + 1, emblem_shadow);

    // Specular highlight on upper-left
    blend_pixel(img, cx - 4, cy - 5, rgba(255, 255, 255, 220));
    blend_pixel(img, cx - 5, cy - 4, rgba(255, 255, 255, 170));
    blend_pixel(img, cx - 3, cy - 6, rgba(255, 255, 255, 140));
}

fn draw_powerup_megabomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Bigger bomb with "!!" in red, slight glow around it
    // Glow aura
    blend_circle(img, cx, cy + 1, 10, rgba(255, 100, 50, 30));

    // Large bomb body
    fill_circle(img, cx, cy + 1, 8, BLACK);
    let bomb_stops = [
        rgb(115, 112, 130),
        rgb(78, 75, 92),
        rgb(52, 50, 65),
        rgb(35, 33, 48),
        rgb(20, 18, 30),
    ];
    smooth_sphere(img, cx, cy + 1, 7, &bomb_stops);

    // Fuse stem (thick)
    fill_rect(img, cx - 1, cy - 7, 3, 2, BLACK);
    set_pixel(img, cx, cy - 7, rgb(160, 120, 60));
    set_pixel(img, cx - 1, cy - 7, rgb(140, 100, 50));
    set_pixel(img, cx + 1, cy - 7, rgb(140, 100, 50));
    // Big threatening spark
    blend_pixel(img, cx, cy - 8, rgba(255, 240, 100, 255));
    blend_pixel(img, cx - 1, cy - 8, rgba(255, 200, 50, 200));
    blend_pixel(img, cx + 1, cy - 8, rgba(255, 200, 50, 200));
    blend_pixel(img, cx, cy - 9, rgba(255, 160, 30, 150));

    // Red "!!" on bomb face
    let exc_c = rgb(255, 60, 60);
    let exc_hi = rgb(255, 130, 130);
    // First "!"
    fill_rect(img, cx - 3, cy - 3, 2, 5, BLACK);
    fill_rect(img, cx - 3, cy - 3, 1, 4, exc_c);
    set_pixel(img, cx - 3, cy - 3, exc_hi);
    set_pixel(img, cx - 3, cy + 2, exc_c); // dot
    // Second "!"
    fill_rect(img, cx + 1, cy - 3, 2, 5, BLACK);
    fill_rect(img, cx + 1, cy - 3, 1, 4, exc_c);
    set_pixel(img, cx + 1, cy - 3, exc_hi);
    set_pixel(img, cx + 1, cy + 2, exc_c); // dot
}

fn draw_powerup_ghost(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Cute ghost shape with big eyes, wavy bottom tendrils, semi-transparent
    let ghost_c = rgba(225, 228, 242, 170);
    let ghost_hi = rgba(255, 255, 255, 195);
    let ghost_shadow = rgba(175, 180, 205, 145);

    // Ghost head (rounded dome)
    for dy in -7i32..=0 {
        for dx in -6i32..=6 {
            let ex = dx as f32 / 6.0;
            let ey = (dy + 7) as f32 / 7.0 - 1.0;
            if ex * ex + ey * ey > 1.0 { continue; }
            let ed = (ex * ex + ey * ey).sqrt();
            // Outline ring
            if ed > 0.82 {
                blend_pixel(img, cx + dx, cy + dy, rgba(0, 0, 0, 130));
                continue;
            }
            let light_dot = -0.6 * ex - 0.6 * ey;
            let c = if light_dot > 0.3 { ghost_hi }
                    else if light_dot > -0.2 { ghost_c }
                    else { ghost_shadow };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // Ghost body (rectangular, tapers)
    for dy in 0i32..=6 {
        let body_hw = if dy < 3 { 6 } else { (6 - (dy - 2)).max(1) };
        for dx in -body_hw..=body_hw {
            if dx == -body_hw || dx == body_hw {
                blend_pixel(img, cx + dx, cy + dy, rgba(0, 0, 0, 130));
                continue;
            }
            let nx = dx as f32 / body_hw as f32;
            let c = if nx < -0.4 { ghost_hi } else if nx > 0.4 { ghost_shadow } else { ghost_c };
            blend_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // Wavy bottom tendrils (4 points)
    for i in 0..4i32 {
        let bx = cx - 5 + i * 3;
        let extra = if i % 2 == 0 { 2 } else { 0 };
        for ddx in 0..2 {
            blend_pixel(img, bx + ddx, cy + 7 + extra, ghost_c);
            if extra > 0 {
                blend_pixel(img, bx + ddx, cy + 7, ghost_c);
                blend_pixel(img, bx + ddx, cy + 8, ghost_shadow);
            }
        }
    }

    // Big expressive eyes (dark circles with highlights)
    fill_circle(img, cx - 3, cy - 2, 2, rgb(15, 15, 30));
    fill_circle(img, cx + 3, cy - 2, 2, rgb(15, 15, 30));
    // White highlight in each eye (upper-left)
    set_pixel(img, cx - 4, cy - 3, rgb(255, 255, 255));
    set_pixel(img, cx + 2, cy - 3, rgb(255, 255, 255));
    // Cute small "o" mouth
    set_pixel(img, cx - 1, cy + 2, rgba(15, 15, 30, 140));
    set_pixel(img, cx, cy + 2, rgba(15, 15, 30, 140));
    set_pixel(img, cx + 1, cy + 2, rgba(15, 15, 30, 140));
}

fn draw_powerup_remotebomb(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Bomb with red antenna and signal wave arcs
    // Bomb body
    fill_circle(img, cx, cy + 2, 6, BLACK);
    let bomb_stops = [
        rgb(108, 108, 122),
        rgb(74, 74, 88),
        rgb(50, 50, 64),
        rgb(35, 35, 48),
        rgb(22, 22, 32),
    ];
    smooth_sphere(img, cx, cy + 2, 5, &bomb_stops);

    // Antenna stem (metallic, 1px wide)
    fill_rect(img, cx - 1, cy - 6, 3, 5, BLACK);
    set_pixel(img, cx, cy - 5, rgb(195, 195, 205));
    set_pixel(img, cx, cy - 4, rgb(180, 180, 192));
    set_pixel(img, cx, cy - 3, rgb(165, 165, 178));
    set_pixel(img, cx, cy - 2, rgb(150, 150, 165));

    // Red antenna tip (glowing ball)
    fill_circle(img, cx, cy - 7, 2, BLACK);
    fill_circle(img, cx, cy - 7, 1, rgb(255, 55, 55));
    set_pixel(img, cx, cy - 7, rgb(255, 110, 110));
    // Glow around tip
    blend_pixel(img, cx - 1, cy - 8, rgba(255, 55, 55, 70));
    blend_pixel(img, cx + 1, cy - 8, rgba(255, 55, 55, 70));
    blend_pixel(img, cx, cy - 9, rgba(255, 55, 55, 50));

    // Signal wave arcs emanating from tip
    let sig1 = rgba(255, 255, 110, 210);
    let sig2 = rgba(255, 255, 110, 150);
    let sig3 = rgba(255, 255, 110, 90);
    // Right arcs (concentric)
    set_pixel(img, cx + 3, cy - 7, sig1);
    set_pixel(img, cx + 3, cy - 8, sig1);
    set_pixel(img, cx + 5, cy - 6, sig2);
    set_pixel(img, cx + 5, cy - 7, sig2);
    set_pixel(img, cx + 5, cy - 8, sig2);
    set_pixel(img, cx + 7, cy - 7, sig3);
    // Left arcs
    set_pixel(img, cx - 3, cy - 7, sig1);
    set_pixel(img, cx - 3, cy - 8, sig1);
    set_pixel(img, cx - 5, cy - 6, sig2);
    set_pixel(img, cx - 5, cy - 7, sig2);
    set_pixel(img, cx - 5, cy - 8, sig2);
    set_pixel(img, cx - 7, cy - 7, sig3);
}

fn draw_powerup_blastpierce(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Arrow shape piercing through a small wall block
    let wall_hi = rgb(175, 175, 190);
    let wall_c = rgb(140, 140, 155);
    let wall_dark = rgb(105, 105, 120);

    // Small wall block (centered)
    fill_rect(img, cx - 4, cy - 4, 9, 9, BLACK);
    fill_rect(img, cx - 3, cy - 3, 7, 7, wall_c);
    fill_rect(img, cx - 3, cy - 3, 7, 1, wall_hi);
    fill_rect(img, cx - 3, cy - 3, 1, 7, lighten_color(wall_hi, 10));
    fill_rect(img, cx + 2, cy - 3, 2, 7, wall_dark);
    fill_rect(img, cx - 3, cy + 2, 7, 2, darken_color(wall_dark, 10));

    // Glowing orange arrow piercing through
    let arrow_c = rgb(255, 165, 35);
    let arrow_hi = rgb(255, 225, 105);
    let arrow_dark = darken_color(arrow_c, 35);

    // Arrow glow aura (subtle)
    for dy in -2i32..=2 {
        for dx in -9i32..=9 {
            let d = dy.abs() as f32;
            if d > 1.5 { continue; }
            let a = (30.0 * (1.0 - d / 2.0)) as u8;
            blend_pixel(img, cx + dx, cy + dy, rgba(255, 140, 20, a));
        }
    }

    // Arrow shaft with outline (fits within 32px)
    fill_rect(img, cx - 9, cy - 1, 19, 3, BLACK);
    fill_rect(img, cx - 8, cy, 17, 1, arrow_c);
    fill_rect(img, cx - 8, cy - 1, 17, 1, arrow_hi);
    fill_rect(img, cx - 8, cy + 1, 17, 1, arrow_dark);

    // Arrowhead (pointed triangle)
    set_pixel(img, cx + 9, cy - 1, arrow_c);
    set_pixel(img, cx + 9, cy, arrow_hi);
    set_pixel(img, cx + 9, cy + 1, arrow_c);
    set_pixel(img, cx + 10, cy, arrow_hi);

    // Tail fletching
    set_pixel(img, cx - 9, cy - 2, arrow_dark);
    set_pixel(img, cx - 9, cy + 2, arrow_dark);
    set_pixel(img, cx - 10, cy - 2, arrow_c);
    set_pixel(img, cx - 10, cy + 2, arrow_c);

    // Crack marks at entry/exit
    set_pixel(img, cx - 4, cy - 2, rgb(80, 70, 60));
    set_pixel(img, cx - 5, cy, rgb(80, 70, 60));
    set_pixel(img, cx - 4, cy + 2, rgb(80, 70, 60));
    set_pixel(img, cx + 4, cy - 2, rgb(80, 70, 60));
    set_pixel(img, cx + 5, cy, rgb(80, 70, 60));
    set_pixel(img, cx + 4, cy + 2, rgb(80, 70, 60));
}

fn draw_powerup_bigplayer(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Bold upward chevron/arrow with green glow
    let arrow_c = rgb(65, 215, 65);
    let arrow_hi = rgb(135, 255, 135);
    let arrow_dark = rgb(35, 160, 35);
    let arrow_deep = rgb(18, 115, 18);

    // Green glow aura
    blend_circle(img, cx, cy, 9, rgba(60, 255, 60, 30));

    // Arrow shaft (cylindrical shading)
    fill_rect(img, cx - 3, cy, 7, 8, BLACK);
    shade_rect_cylinder(img, cx - 2, cy + 1, 5, 6, arrow_hi, arrow_c, arrow_dark);
    fill_rect(img, cx - 2, cy + 6, 5, 1, arrow_deep);

    // Arrowhead (chevron pointing up)
    for dy in 0..6i32 {
        let half_w = 6 - dy;
        let row_y = cy - 1 - dy;
        // Outline row
        fill_rect(img, cx - half_w - 1, row_y, (half_w * 2 + 3) as u32, 1, BLACK);
        // Fill with gradient
        for dx in -half_w..=half_w {
            let t = (dx + half_w) as f32 / (half_w * 2).max(1) as f32;
            let c = if t < 0.25 { arrow_hi }
                    else if t < 0.6 { arrow_c }
                    else if t < 0.85 { arrow_dark }
                    else { arrow_deep };
            set_pixel(img, cx + dx, row_y, c);
        }
    }
    // Top point
    set_pixel(img, cx, cy - 7, BLACK);
    set_pixel(img, cx, cy - 6, arrow_c);

    // Glow accents
    blend_pixel(img, cx - 4, cy - 4, rgba(80, 255, 80, 50));
    blend_pixel(img, cx + 4, cy - 4, rgba(80, 255, 80, 50));
    blend_pixel(img, cx, cy - 8, rgba(80, 255, 80, 40));
}

fn draw_powerup_speedboost(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Double lightning bolt in bright cyan with electric glow
    let bolt_c = rgb(85, 230, 255);
    let bolt_hi = rgb(205, 255, 255);
    let bolt_dark = rgb(35, 170, 215);

    // Electric glow behind bolts
    blend_ellipse(img, cx, cy, 8, 7, rgba(50, 200, 255, 40));

    // Two lightning bolts side by side
    let lx = cx - 4;
    draw_lightning_bolt(img, lx, cy - 7, bolt_c, bolt_hi, bolt_dark);
    let rx = cx + 2;
    draw_lightning_bolt(img, rx, cy - 7, bolt_c, bolt_hi, bolt_dark);

    // Electric sparkle particles
    blend_pixel(img, cx - 7, cy - 4, rgba(200, 255, 255, 150));
    blend_pixel(img, cx + 8, cy - 2, rgba(200, 255, 255, 130));
    blend_pixel(img, cx - 3, cy - 8, rgba(200, 255, 255, 110));
    blend_pixel(img, cx + 5, cy + 5, rgba(200, 255, 255, 100));
}

fn draw_lightning_bolt(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>, hi: Rgba<u8>, dark: Rgba<u8>) {
    // Top wide segment (with outline and gradient)
    fill_rect(img, x - 1, y - 1, 7, 5, BLACK);
    fill_rect(img, x, y, 5, 3, c);
    fill_rect(img, x, y, 5, 1, hi);
    fill_rect(img, x, y + 2, 5, 1, dark);

    // Middle diagonal connector
    fill_rect(img, x, y + 3, 6, 3, BLACK);
    fill_rect(img, x + 1, y + 3, 4, 2, c);
    set_pixel(img, x + 1, y + 3, hi);

    // Wide middle segment
    fill_rect(img, x - 3, y + 4, 9, 5, BLACK);
    fill_rect(img, x - 2, y + 5, 7, 3, c);
    fill_rect(img, x - 2, y + 5, 7, 1, hi);
    fill_rect(img, x - 2, y + 7, 7, 1, dark);

    // Lower diagonal connector
    fill_rect(img, x - 2, y + 7, 6, 4, BLACK);
    fill_rect(img, x - 1, y + 8, 4, 2, c);
    set_pixel(img, x - 1, y + 8, hi);

    // Bottom tip (pointed)
    fill_rect(img, x - 1, y + 9, 5, 4, BLACK);
    fill_rect(img, x, y + 10, 3, 2, c);
    fill_rect(img, x + 1, y + 12, 3, 3, BLACK);
    fill_rect(img, x + 1, y + 12, 2, 2, dark);
    set_pixel(img, x + 2, y + 14, dark);
    set_pixel(img, x + 2, y + 14, BLACK);
    set_pixel(img, x + 2, y + 13, dark);
}

fn draw_powerup_extralife(img: &mut RgbaImage, cx: i32, cy: i32) {
    // Red heart with white specular highlight and pink shading
    let heart_hi = rgb(255, 155, 178);
    let heart_c = rgb(238, 48, 78);
    let heart_dark = rgb(180, 28, 55);
    let heart_deep = rgb(125, 15, 35);

    // Heart outline (lobes + bottom taper)
    fill_circle(img, cx - 3, cy - 2, 5, BLACK);
    fill_circle(img, cx + 3, cy - 2, 5, BLACK);
    for dy in 0..8i32 {
        let half_w: i32 = (7 - dy).max(0);
        if half_w > 0 {
            fill_rect(img, cx - half_w - 1, cy + dy, (half_w * 2 + 3) as u32, 1, BLACK);
        }
    }
    set_pixel(img, cx, cy + 7, BLACK);

    // Fill heart lobes
    fill_circle(img, cx - 3, cy - 2, 4, heart_c);
    fill_circle(img, cx + 3, cy - 2, 4, heart_c);

    // Lobe gradient shading
    for lobe_cx in [cx - 3, cx + 3] {
        for dy in -4i32..=0 {
            for dx in -4i32..=4 {
                if dx * dx + dy * dy > 16 { continue; }
                let nx = dx as f32 / 4.0;
                let ny = dy as f32 / 4.0;
                let light_dot = -0.6 * nx - 0.6 * ny;
                let c = if light_dot > 0.4 {
                    heart_hi
                } else if light_dot > 0.0 {
                    mix_color(heart_c, heart_hi, light_dot / 0.4)
                } else if light_dot > -0.4 {
                    heart_c
                } else {
                    heart_dark
                };
                set_pixel(img, lobe_cx + dx, cy - 2 + dy, c);
            }
        }
    }

    // Fill bottom taper with gradient
    for dy in 0..7i32 {
        let half_w: i32 = (6 - dy).max(0);
        if half_w <= 0 { continue; }
        for dx in -half_w..=half_w {
            let nx = dx as f32 / half_w.max(1) as f32;
            let ny = dy as f32 / 6.0;
            let light_dot = -0.6 * nx - 0.6 * ny;
            let c = if light_dot > 0.3 {
                heart_hi
            } else if light_dot > 0.0 {
                mix_color(heart_c, heart_hi, light_dot / 0.3)
            } else if light_dot > -0.3 {
                mix_color(heart_dark, heart_c, (light_dot + 0.3) / 0.3)
            } else {
                heart_deep
            };
            set_pixel(img, cx + dx, cy + dy, c);
        }
    }

    // Bright white specular highlight on left lobe
    set_pixel(img, cx - 5, cy - 4, rgb(255, 255, 255));
    set_pixel(img, cx - 4, cy - 4, rgb(255, 225, 235));
    set_pixel(img, cx - 5, cy - 5, rgb(255, 242, 248));
    set_pixel(img, cx - 6, cy - 3, rgb(255, 205, 220));
    blend_pixel(img, cx - 4, cy - 5, rgba(255, 255, 255, 180));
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
