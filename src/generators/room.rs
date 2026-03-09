use bevy_gaussian_splatting::gaussian::formats::planar_3d::Gaussian3d;

use crate::generator::{GeneratorContext, SplatGenerator, make_gaussian, splat};

/// A cozy indoor room diorama — three walls, floor, ceiling, and furniture.
pub struct Room;

// Room dimensions (half-extents for X/Z, full height for Y).
const W: f32 = 3.0;
const H: f32 = 2.7;
const D: f32 = 3.0;
const THIN: f32 = 0.005; // surface thickness

// ── Colour palette ──────────────────────────────────────────────────────────
const FLOOR_C: [f32; 3] = [0.45, 0.28, 0.14];
const CEILING_C: [f32; 3] = [0.92, 0.90, 0.85];
const WALL_C: [f32; 3] = [0.82, 0.78, 0.68];
const DARK_WOOD: [f32; 3] = [0.32, 0.18, 0.08];
const LIGHT_WOOD: [f32; 3] = [0.42, 0.26, 0.13];
const METAL: [f32; 3] = [0.25, 0.25, 0.27];
const SKY: [f32; 3] = [0.50, 0.70, 0.92];

const BOOK_COLORS: [[f32; 3]; 6] = [
    [0.55, 0.08, 0.08],
    [0.08, 0.38, 0.12],
    [0.10, 0.12, 0.48],
    [0.48, 0.38, 0.08],
    [0.45, 0.08, 0.38],
    [0.62, 0.45, 0.08],
];

// ── Grid resolutions (tuned for ~500K total splats) ──────────────────────────
const FLOOR_RES: usize = 370;     // 370² = 136,900
const CEIL_RES: usize = 340;      // 340² = 115,600
const WALL_X: usize = 370;        // back wall & side walls
const WALL_Y: usize = 185;        // vertical resolution for walls
const TABLE_RX: usize = 100;
const TABLE_RZ: usize = 60;
const TABLE_LEG_SEG: usize = 50;
const CHAIR_SEAT: usize = 25;
const CHAIR_LEG_SEG: usize = 15;
const CHAIR_BACK_Y: usize = 15;
const RUG_RES: usize = 200;       // 200² × π/4 ≈ 31K
const LAMP_POLE: usize = 50;
const LAMP_SHADE: usize = 40;
const SHELF_SIDE_Y: usize = 50;
const SHELF_PLANK_X: usize = 40;
const BOOKS_PER_SHELF: usize = 50;
const DUST_COUNT: usize = 200;

impl SplatGenerator for Room {
    fn name(&self) -> &str {
        "Indoor Room"
    }
    fn description(&self) -> &str {
        "Cozy room diorama — walls, table, lamp, bookshelf"
    }

    fn generate(&self, ctx: &GeneratorContext) -> Vec<Gaussian3d> {
        let mut out = Vec::with_capacity(520_000);
        let t = ctx.time;

        // ── Floor ──────────────────────────────────────────────────────
        let fsp = W * 2.0 / FLOOR_RES as f32;
        let fsz = fsp * 0.55;
        for ix in 0..FLOOR_RES {
            for iz in 0..FLOOR_RES {
                let x = -W + (ix as f32 + 0.5) * fsp;
                let z = -D + (iz as f32 + 0.5) * fsp;
                let v = (x * 3.0).sin() * 0.04 + (z * 7.0).cos() * 0.02;
                out.push(make_gaussian(
                    [x, 0.0, z],
                    [FLOOR_C[0] + v, FLOOR_C[1] + v * 0.7, FLOOR_C[2] + v * 0.4],
                    [fsz, THIN, fsz],
                    0.95,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Ceiling ────────────────────────────────────────────────────
        let csp = W * 2.0 / CEIL_RES as f32;
        let csz = csp * 0.55;
        for ix in 0..CEIL_RES {
            for iz in 0..CEIL_RES {
                let x = -W + (ix as f32 + 0.5) * csp;
                let z = -D + (iz as f32 + 0.5) * csp;
                out.push(make_gaussian(
                    [x, H, z],
                    CEILING_C,
                    [csz, THIN, csz],
                    0.88,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Back wall (z = −D) with window cutout ──────────────────────
        let spx = W * 2.0 / WALL_X as f32;
        let spy = H / WALL_Y as f32;
        let szx = spx * 0.55;
        let szy = spy * 0.55;

        for ix in 0..WALL_X {
            for iy in 0..WALL_Y {
                let x = -W + (ix as f32 + 0.5) * spx;
                let y = (iy as f32 + 0.5) * spy;
                let in_window = x.abs() < 1.0 && y > 0.9 && y < 2.1;
                if in_window {
                    let shimmer = 0.04 * (t * 0.5).sin();
                    out.push(make_gaussian(
                        [x, y, -D + 0.01],
                        [SKY[0] + shimmer, SKY[1] + shimmer, SKY[2] + shimmer],
                        [szx, szy, THIN * 2.0],
                        0.6,
                        [1.0, 0.0, 0.0, 0.0],
                    ));
                } else {
                    out.push(make_gaussian(
                        [x, y, -D],
                        WALL_C,
                        [szx, szy, THIN],
                        0.92,
                        [1.0, 0.0, 0.0, 0.0],
                    ));
                }
            }
        }

        // ── Left wall (x = −W) ────────────────────────────────────────
        let spz = D * 2.0 / WALL_X as f32;
        let szz = spz * 0.55;
        for iz in 0..WALL_X {
            for iy in 0..WALL_Y {
                let z = -D + (iz as f32 + 0.5) * spz;
                let y = (iy as f32 + 0.5) * spy;
                out.push(make_gaussian(
                    [-W, y, z],
                    WALL_C,
                    [THIN, szy, szz],
                    0.92,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Right wall (x = W) ────────────────────────────────────────
        for iz in 0..WALL_X {
            for iy in 0..WALL_Y {
                let z = -D + (iz as f32 + 0.5) * spz;
                let y = (iy as f32 + 0.5) * spy;
                out.push(make_gaussian(
                    [W, y, z],
                    WALL_C,
                    [THIN, szy, szz],
                    0.92,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Table (centre of room) ────────────────────────────────────
        let table_h = 0.75;
        let tw = 1.2_f32;
        let td = 0.6_f32;

        let tsx = tw * 2.0 / TABLE_RX as f32;
        let tsz = td * 2.0 / TABLE_RZ as f32;
        for ix in 0..TABLE_RX {
            for iz in 0..TABLE_RZ {
                let x = -tw + (ix as f32 + 0.5) * tsx;
                let z = -td + (iz as f32 + 0.5) * tsz;
                out.push(make_gaussian(
                    [x, table_h, z],
                    DARK_WOOD,
                    [tsx * 0.55, 0.018, tsz * 0.55],
                    0.95,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }
        // Legs
        let leg_step = table_h / (TABLE_LEG_SEG as f32 * 2.0);
        for &[lx, lz] in &[
            [-tw + 0.08, -td + 0.08],
            [tw - 0.08, -td + 0.08],
            [-tw + 0.08, td - 0.08],
            [tw - 0.08, td - 0.08],
        ] {
            for i in 0..TABLE_LEG_SEG {
                let y = (i as f32 + 0.5) / TABLE_LEG_SEG as f32 * table_h;
                out.push(make_gaussian(
                    [lx, y, lz],
                    DARK_WOOD,
                    [0.025, leg_step, 0.025],
                    0.95,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Chairs ─────────────────────────────────────────────────────
        push_chair(&mut out, 0.0, td + 0.55, false);
        push_chair(&mut out, 0.0, -td - 0.55, true);

        // ── Rug (oval, Persian-style rings) ────────────────────────────
        let rug_r = 1.8_f32;
        let rug_sp = rug_r * 2.0 / RUG_RES as f32;
        let rug_sz = rug_sp * 0.52;
        for ix in 0..RUG_RES {
            for iz in 0..RUG_RES {
                let x = -rug_r + (ix as f32 + 0.5) * rug_sp;
                let z = -rug_r + (iz as f32 + 0.5) * rug_sp;
                let d = (x / rug_r).powi(2) + (z / rug_r).powi(2);
                if d > 1.0 {
                    continue;
                }
                let color = match (d * 5.0).floor() as i32 % 3 {
                    0 => [0.55, 0.08, 0.08],
                    1 => [0.12, 0.08, 0.35],
                    _ => [0.60, 0.50, 0.12],
                };
                out.push(make_gaussian(
                    [x, 0.003, z],
                    color,
                    [rug_sz, 0.001, rug_sz],
                    0.92,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Floor lamp (back-left corner) ──────────────────────────────
        let (lx, lz) = (-2.2, -2.2);
        let pole_h = 1.6;
        let pole_step = pole_h / (LAMP_POLE as f32 * 2.0);
        for i in 0..LAMP_POLE {
            let y = (i as f32 + 0.5) / LAMP_POLE as f32 * pole_h;
            out.push(make_gaussian(
                [lx, y, lz],
                METAL,
                [0.015, pole_step, 0.015],
                0.95,
                [1.0, 0.0, 0.0, 0.0],
            ));
        }
        // Shade ring
        for i in 0..LAMP_SHADE {
            let a = i as f32 / LAMP_SHADE as f32 * std::f32::consts::TAU;
            out.push(make_gaussian(
                [lx + a.cos() * 0.18, 1.7, lz + a.sin() * 0.18],
                [0.85, 0.78, 0.62],
                [0.06, 0.06, 0.06],
                0.82,
                [1.0, 0.0, 0.0, 0.0],
            ));
        }
        // Warm glow (animated flicker)
        let flicker = 0.08 * (t * 4.0).sin() * (t * 9.0).cos();
        out.push(make_gaussian(
            [lx, 1.55, lz],
            [1.1 + flicker, 0.9 + flicker * 0.5, 0.55],
            [0.12, 0.08, 0.12],
            0.5 + flicker * 0.15,
            [1.0, 0.0, 0.0, 0.0],
        ));
        // Light pool on the floor
        out.push(make_gaussian(
            [lx, 0.01, lz],
            [0.7 + flicker * 0.5, 0.5 + flicker * 0.3, 0.25],
            [0.5, 0.002, 0.5],
            0.25 + flicker * 0.1,
            [1.0, 0.0, 0.0, 0.0],
        ));

        // ── Bookshelf (against back-right wall) ───────────────────────
        let (bx, bz) = (2.0, -D + 0.25);
        let bw = 0.8_f32;
        let bh = 1.8_f32;

        // Side panels
        let side_step = bh / (SHELF_SIDE_Y as f32 * 2.0);
        for iy in 0..SHELF_SIDE_Y {
            let y = (iy as f32 + 0.5) / SHELF_SIDE_Y as f32 * bh;
            for &dx in &[-bw, bw] {
                out.push(make_gaussian(
                    [bx + dx, y, bz],
                    DARK_WOOD,
                    [0.015, side_step, 0.08],
                    0.95,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }
        // Shelf planks (4 levels)
        let plank_w = bw * 2.0 / SHELF_PLANK_X as f32;
        for s in 0..4 {
            let y = s as f32 / 3.0 * bh;
            for ix in 0..SHELF_PLANK_X {
                let x = bx - bw + (ix as f32 + 0.5) * plank_w;
                out.push(make_gaussian(
                    [x, y, bz],
                    DARK_WOOD,
                    [plank_w * 0.55, 0.012, 0.08],
                    0.95,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }
        // Books on the lower three shelves
        let book_spacing = (bw * 2.0 - 0.04) / BOOKS_PER_SHELF as f32;
        for s in 0..3 {
            let y_base = s as f32 / 3.0 * bh + 0.03;
            let shelf_gap = bh / 3.0;
            let book_h = shelf_gap * 0.65;
            for b in 0..BOOKS_PER_SHELF {
                let x = bx - bw + 0.02 + (b as f32 + 0.5) * book_spacing;
                if x > bx + bw - 0.02 {
                    break;
                }
                out.push(make_gaussian(
                    [x, y_base + book_h * 0.5, bz],
                    BOOK_COLORS[b % BOOK_COLORS.len()],
                    [book_spacing * 0.4, book_h * 0.42, 0.06],
                    0.92,
                    [1.0, 0.0, 0.0, 0.0],
                ));
            }
        }

        // ── Floating dust motes (subtle animation) ────────────────────
        for i in 0..DUST_COUNT {
            let p = i as f32 * 1.618;
            let x = (p * 2.3 + t * 0.05).sin() * 2.0;
            let y = 0.5 + ((p * 1.7 + t * 0.08).sin() * 0.5 + 0.5) * 2.0;
            let z = (p * 3.1 + t * 0.04).cos() * 2.0;
            let b = 0.3 + 0.2 * (p + t * 0.3).sin();
            out.push(splat(
                [x, y, z],
                [b, b, b * 0.8],
                0.008,
                0.15 + 0.1 * (p + t).sin().abs(),
            ));
        }

        out
    }
}

// ── Chair helper ────────────────────────────────────────────────────────────

fn push_chair(out: &mut Vec<Gaussian3d>, cx: f32, cz: f32, back_at_neg_z: bool) {
    let seat_h = 0.45;
    let ss = 0.25;
    let back_h = 0.82;
    let sp = ss * 2.0 / CHAIR_SEAT as f32;

    // Seat
    for ix in 0..CHAIR_SEAT {
        for iz in 0..CHAIR_SEAT {
            let x = cx - ss + (ix as f32 + 0.5) * sp;
            let z = cz - ss + (iz as f32 + 0.5) * sp;
            out.push(make_gaussian(
                [x, seat_h, z],
                LIGHT_WOOD,
                [sp * 0.55, 0.012, sp * 0.55],
                0.93,
                [1.0, 0.0, 0.0, 0.0],
            ));
        }
    }

    // Legs
    let leg_step = seat_h / (CHAIR_LEG_SEG as f32 * 2.0);
    for &[dx, dz] in &[
        [-ss + 0.04, -ss + 0.04],
        [ss - 0.04, -ss + 0.04],
        [-ss + 0.04, ss - 0.04],
        [ss - 0.04, ss - 0.04],
    ] {
        for i in 0..CHAIR_LEG_SEG {
            let y = (i as f32 + 0.5) / CHAIR_LEG_SEG as f32 * seat_h;
            out.push(make_gaussian(
                [cx + dx, y, cz + dz],
                LIGHT_WOOD,
                [0.015, leg_step, 0.015],
                0.93,
                [1.0, 0.0, 0.0, 0.0],
            ));
        }
    }

    // Chair back
    let back_z = if back_at_neg_z {
        cz - ss + 0.02
    } else {
        cz + ss - 0.02
    };
    let back_step = (back_h - seat_h) / (CHAIR_BACK_Y as f32 * 2.0);
    for ix in 0..CHAIR_SEAT {
        for iy in 0..CHAIR_BACK_Y {
            let x = cx - ss + (ix as f32 + 0.5) * sp;
            let y = seat_h + (iy as f32 + 0.5) / CHAIR_BACK_Y as f32 * (back_h - seat_h);
            out.push(make_gaussian(
                [x, y, back_z],
                LIGHT_WOOD,
                [sp * 0.55, back_step, 0.012],
                0.93,
                [1.0, 0.0, 0.0, 0.0],
            ));
        }
    }
}
