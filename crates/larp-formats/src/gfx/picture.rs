//! A sprite of a movie read as a picture: the fills and lines of the shapes
//! it places in its first frame, placed and coloured as it places them, for
//! drawing outside the title.
//!
//! Reads `DefineShape` to `DefineShape4` with solid and gradient fills and
//! solid lines, and sprites placed in sprites. A picture with a bitmap fill,
//! a mask, or a character of another kind is not read.

use std::collections::HashMap;

use super::{
    DEFINE_SHAPE_3, DEFINE_SPRITE, END, Movie, PLACE_OBJECT, PLACE_OBJECT_2, PLACE_OBJECT_3,
    SHOW_FRAME, tags, u16_at,
};

const DEFINE_SHAPE: u16 = 2;
const DEFINE_SHAPE_2: u16 = 22;
const DEFINE_SHAPE_4: u16 = 83;
/// How deep sprites may be placed in sprites.
const DEEPEST: u32 = 8;

/// A position in twips, y down.
pub type At = [f64; 2];

/// A piece of an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Line(At, At),
    /// From, control point, to.
    Curve(At, At, At),
}

/// `x' = a x + c y + tx`, `y' = b x + d y + ty`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub [f64; 6]);

impl Matrix {
    pub const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    #[must_use]
    pub fn apply(&self, [x, y]: At) -> At {
        let [a, b, c, d, tx, ty] = self.0;
        [a * x + c * y + tx, b * x + d * y + ty]
    }

    /// This after `first`.
    #[must_use]
    pub fn after(&self, first: &Matrix) -> Matrix {
        let [a, b, c, d, tx, ty] = self.0;
        let [e, f, g, h, ux, uy] = first.0;
        Matrix([
            a * e + c * f,
            b * e + d * f,
            a * g + c * h,
            b * g + d * h,
            a * ux + c * uy + tx,
            b * ux + d * uy + ty,
        ])
    }

    /// The matrix undoing this one, when there is one.
    #[must_use]
    pub fn inverse(&self) -> Option<Matrix> {
        let [a, b, c, d, tx, ty] = self.0;
        let det = a * d - b * c;
        if det.abs() < 1e-12 {
            return None;
        }
        let [ia, ib, ic, id] = [d / det, -b / det, -c / det, a / det];
        Some(Matrix([
            ia,
            ib,
            ic,
            id,
            -(ia * tx + ic * ty),
            -(ib * tx + id * ty),
        ]))
    }

    /// How much it scales lengths, on average.
    #[must_use]
    pub fn scale(&self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs().sqrt()
    }
}

/// A colour transform: each channel times a factor (of 256) plus a term.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tint {
    times: [i32; 4],
    plus: [i32; 4],
}

impl Tint {
    const NONE: Tint = Tint {
        times: [256; 4],
        plus: [0; 4],
    };

    fn apply(&self, rgba: [u8; 4]) -> [u8; 4] {
        std::array::from_fn(|i| {
            (i32::from(rgba[i]) * self.times[i] / 256 + self.plus[i]).clamp(0, 255) as u8
        })
    }

    /// This after `first`.
    fn after(&self, first: &Tint) -> Tint {
        Tint {
            times: std::array::from_fn(|i| first.times[i] * self.times[i] / 256),
            plus: std::array::from_fn(|i| first.plus[i] * self.times[i] / 256 + self.plus[i]),
        }
    }
}

/// What a layer is painted with.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid([u8; 4]),
    /// Colour stops (a ratio of 255 and a colour) across the gradient's own
    /// square, -16384 to 16384 twips: along x, or out from its middle when
    /// `radial`. `to_square` takes a picture position into the square.
    Gradient {
        radial: bool,
        stops: Vec<(u8, [u8; 4])>,
        to_square: Matrix,
    },
}

impl Paint {
    /// The colour at a picture position.
    #[must_use]
    pub fn at(&self, at: At) -> [u8; 4] {
        match self {
            Paint::Solid(rgba) => *rgba,
            Paint::Gradient {
                radial,
                stops,
                to_square,
            } => {
                let [x, y] = to_square.apply(at);
                let t = if *radial {
                    (x * x + y * y).sqrt() / 16384.0
                } else {
                    (x + 16384.0) / 32768.0
                };
                let r = (t.clamp(0.0, 1.0) * 255.0) as f32;
                let Some(first) = stops.first() else {
                    return [0; 4];
                };
                let mut before = *first;
                for &stop in stops {
                    if f32::from(stop.0) >= r {
                        let span = f32::from(stop.0) - f32::from(before.0);
                        let s = if span > 0.0 {
                            (r - f32::from(before.0)) / span
                        } else {
                            1.0
                        };
                        return std::array::from_fn(|i| {
                            (f32::from(before.1[i])
                                + (f32::from(stop.1[i]) - f32::from(before.1[i])) * s)
                                .round() as u8
                        });
                    }
                    before = stop;
                }
                before.1
            }
        }
    }
}

/// One fill or line of a shape, back to front.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub paint: Paint,
    /// The line's width in twips; `None` for a fill. A fill's pieces run
    /// with it on their right, so that they wind around it (nonzero).
    pub width: Option<f64>,
    pub pieces: Vec<Piece>,
}

/// A sprite's look: its layers, back to front.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub layers: Vec<Layer>,
}

impl Picture {
    /// Left, top, right, bottom, lines' widths included.
    #[must_use]
    pub fn bounds(&self) -> Option<[f64; 4]> {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for layer in &self.layers {
            let half = layer.width.unwrap_or(0.0) / 2.0;
            for piece in &layer.pieces {
                let points: &[At] = match piece {
                    Piece::Line(p, q) => &[*p, *q],
                    Piece::Curve(p, c, q) => &[*p, *c, *q],
                };
                for &[x, y] in points {
                    b = [
                        b[0].min(x - half),
                        b[1].min(y - half),
                        b[2].max(x + half),
                        b[3].max(y + half),
                    ];
                }
            }
        }
        (b[0] < b[2] && b[1] < b[3]).then_some(b)
    }
}

/// Bits read most significant first.
struct Reader<'a> {
    bytes: &'a [u8],
    bit: usize,
}

impl Reader<'_> {
    fn ub(&mut self, count: u32) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..count {
            let byte = *self.bytes.get(self.bit / 8)?;
            value = (value << 1) | u32::from((byte >> (7 - self.bit % 8)) & 1);
            self.bit += 1;
        }
        Some(value)
    }

    fn sb(&mut self, count: u32) -> Option<i32> {
        let value = self.ub(count)?;
        if count == 0 {
            return Some(0);
        }
        let unused = 32 - count;
        Some((value << unused).cast_signed() >> unused)
    }

    /// A 16.16 fixed-point field.
    fn fb(&mut self, count: u32) -> Option<f64> {
        Some(f64::from(self.sb(count)?) / 65536.0)
    }

    fn align(&mut self) {
        self.bit = self.bit.div_ceil(8) * 8;
    }

    fn u8(&mut self) -> Option<u8> {
        self.align();
        let byte = *self.bytes.get(self.bit / 8)?;
        self.bit += 8;
        Some(byte)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from(self.u8()?) | (u16::from(self.u8()?) << 8))
    }

    fn rect(&mut self) -> Option<()> {
        self.align();
        let width = self.ub(5)?;
        self.ub(4 * width)?;
        self.align();
        Some(())
    }

    fn matrix(&mut self) -> Option<Matrix> {
        self.align();
        let (mut a, mut b, mut c, mut d) = (1.0, 0.0, 0.0, 1.0);
        if self.ub(1)? == 1 {
            let n = self.ub(5)?;
            a = self.fb(n)?;
            d = self.fb(n)?;
        }
        if self.ub(1)? == 1 {
            let n = self.ub(5)?;
            b = self.fb(n)?;
            c = self.fb(n)?;
        }
        let n = self.ub(5)?;
        let (tx, ty) = (self.sb(n)?, self.sb(n)?);
        self.align();
        Some(Matrix([a, b, c, d, f64::from(tx), f64::from(ty)]))
    }

    /// A colour transform with alpha.
    fn tint(&mut self) -> Option<Tint> {
        self.align();
        let (plus, times) = (self.ub(1)? == 1, self.ub(1)? == 1);
        let n = self.ub(4)?;
        let mut tint = Tint::NONE;
        if times {
            for t in &mut tint.times {
                *t = self.sb(n)?;
            }
        }
        if plus {
            for p in &mut tint.plus {
                *p = self.sb(n)?;
            }
        }
        self.align();
        Some(tint)
    }

    fn rgba(&mut self, alpha: bool) -> Option<[u8; 4]> {
        Some([
            self.u8()?,
            self.u8()?,
            self.u8()?,
            if alpha { self.u8()? } else { 0xFF },
        ])
    }

    fn string(&mut self) -> Option<()> {
        while self.u8()? != 0 {}
        Some(())
    }
}

/// A fill style as read: a paint in the shape's own space.
fn fill_style(r: &mut Reader, version: u8) -> Option<Option<(Paint, Option<Matrix>)>> {
    let kind = r.u8()?;
    Some(match kind {
        0x00 => Some((Paint::Solid(r.rgba(version >= 3)?), None)),
        0x10 | 0x12 | 0x13 => {
            let matrix = r.matrix()?;
            let head = r.u8()?;
            let mut stops = Vec::new();
            for _ in 0..(head & 0x0F) {
                stops.push((r.u8()?, r.rgba(version >= 3)?));
            }
            if kind == 0x13 {
                r.u16()?;
            }
            Some((
                Paint::Gradient {
                    radial: kind != 0x10,
                    stops,
                    to_square: Matrix::IDENTITY,
                },
                Some(matrix),
            ))
        }
        // A bitmap: an id and a matrix; not drawn here.
        0x40..=0x43 => {
            r.u16()?;
            r.matrix()?;
            None
        }
        _ => return None,
    })
}

type Style = Option<(Paint, Option<Matrix>)>;

/// The fill and line styles of a shape or of a style change in it.
fn styles(r: &mut Reader, version: u8) -> Option<(Vec<Style>, Vec<(Style, f64)>)> {
    let count = |r: &mut Reader| -> Option<usize> {
        Some(match r.u8()? {
            0xFF if version >= 2 => usize::from(r.u16()?),
            n => usize::from(n),
        })
    };
    let mut fills = Vec::new();
    for _ in 0..count(r)? {
        fills.push(fill_style(r, version)?);
    }
    let mut lines = Vec::new();
    for _ in 0..count(r)? {
        let width = f64::from(r.u16()?);
        if version >= 4 {
            let flags = r.u16()?;
            // Join style 2 (miter) has a limit.
            if (flags >> 4) & 3 == 2 {
                r.u16()?;
            }
            let style = if flags & 0x08 != 0 {
                fill_style(r, version)?
            } else {
                Some((Paint::Solid(r.rgba(true)?), None))
            };
            lines.push((style, width));
        } else {
            lines.push((Some((Paint::Solid(r.rgba(version >= 3)?), None)), width));
        }
    }
    Some((fills, lines))
}

/// A shape's layers, placed by `matrix` and coloured by `tint`. `None` when
/// a used style is a bitmap, or a field cannot be read.
fn shape_layers(body: &[u8], version: u8, matrix: &Matrix, tint: &Tint) -> Option<Vec<Layer>> {
    let mut r = Reader {
        bytes: body,
        bit: 0,
    };
    r.u16()?;
    r.rect()?;
    if version == 4 {
        r.rect()?;
        r.u8()?;
    }
    // Every style read, in order; a record's indices are into the last
    // arrays, starting at `base`.
    let mut all_fills: Vec<Style> = Vec::new();
    let mut all_lines: Vec<(Style, f64)> = Vec::new();
    let mut pieces: Vec<(bool, usize, Piece)> = Vec::new();
    let (fills, lines) = styles(&mut r, version)?;
    let (mut fill_base, mut line_base) = (0, 0);
    all_fills.extend(fills);
    all_lines.extend(lines);
    r.align();
    let (mut fill_bits, mut line_bits) = (r.ub(4)?, r.ub(4)?);
    let (mut at, mut fill0, mut fill1, mut line) = ([0.0, 0.0], 0usize, 0usize, 0usize);
    let index = |i: u32, base: usize| if i == 0 { 0 } else { base + i as usize };
    loop {
        if r.ub(1)? == 0 {
            let flags = r.ub(5)?;
            if flags == 0 {
                break;
            }
            if flags & 0b00001 != 0 {
                let n = r.ub(5)?;
                at = [f64::from(r.sb(n)?), f64::from(r.sb(n)?)];
            }
            if flags & 0b00010 != 0 {
                fill0 = index(r.ub(fill_bits)?, fill_base);
            }
            if flags & 0b00100 != 0 {
                fill1 = index(r.ub(fill_bits)?, fill_base);
            }
            if flags & 0b01000 != 0 {
                line = index(r.ub(line_bits)?, line_base);
            }
            if flags & 0b10000 != 0 {
                if version < 2 {
                    return None;
                }
                let (fills, lines) = styles(&mut r, version)?;
                (fill_base, line_base) = (all_fills.len(), all_lines.len());
                all_fills.extend(fills);
                all_lines.extend(lines);
                r.align();
                (fill_bits, line_bits) = (r.ub(4)?, r.ub(4)?);
                (fill0, fill1, line) = (0, 0, 0);
            }
        } else {
            let straight = r.ub(1)? == 1;
            let n = r.ub(4)? + 2;
            let piece = if straight {
                let (dx, dy) = if r.ub(1)? == 1 {
                    (r.sb(n)?, r.sb(n)?)
                } else if r.ub(1)? == 1 {
                    (0, r.sb(n)?)
                } else {
                    (r.sb(n)?, 0)
                };
                let to = [at[0] + f64::from(dx), at[1] + f64::from(dy)];
                Piece::Line(at, to)
            } else {
                let c = [at[0] + f64::from(r.sb(n)?), at[1] + f64::from(r.sb(n)?)];
                let to = [c[0] + f64::from(r.sb(n)?), c[1] + f64::from(r.sb(n)?)];
                Piece::Curve(at, c, to)
            };
            at = match piece {
                Piece::Line(_, to) | Piece::Curve(_, _, to) => to,
            };
            let placed = match piece {
                Piece::Line(p, q) => Piece::Line(matrix.apply(p), matrix.apply(q)),
                Piece::Curve(p, c, q) => {
                    Piece::Curve(matrix.apply(p), matrix.apply(c), matrix.apply(q))
                }
            };
            let reversed = match placed {
                Piece::Line(p, q) => Piece::Line(q, p),
                Piece::Curve(p, c, q) => Piece::Curve(q, c, p),
            };
            if fill1 != 0 {
                pieces.push((false, fill1, placed));
            }
            if fill0 != 0 {
                pieces.push((false, fill0, reversed));
            }
            if line != 0 {
                pieces.push((true, line, placed));
            }
        }
    }
    // Fills first, each style in its order, then lines.
    let paint_of = |style: &Style| -> Option<Paint> {
        let (paint, own) = style.as_ref()?;
        Some(match paint {
            Paint::Solid(rgba) => Paint::Solid(tint.apply(*rgba)),
            Paint::Gradient { radial, stops, .. } => Paint::Gradient {
                radial: *radial,
                stops: stops.iter().map(|&(r, c)| (r, tint.apply(c))).collect(),
                to_square: matrix.after(&own.unwrap_or(Matrix::IDENTITY)).inverse()?,
            },
        })
    };
    let mut layers = Vec::new();
    for (i, style) in all_fills.iter().enumerate() {
        let mine: Vec<Piece> = pieces
            .iter()
            .filter(|(is_line, s, _)| !is_line && *s == i + 1)
            .map(|(_, _, p)| *p)
            .collect();
        if mine.is_empty() {
            continue;
        }
        layers.push(Layer {
            paint: paint_of(style)?,
            width: None,
            pieces: mine,
        });
    }
    for (i, (style, width)) in all_lines.iter().enumerate() {
        let mine: Vec<Piece> = pieces
            .iter()
            .filter(|(is_line, s, _)| *is_line && *s == i + 1)
            .map(|(_, _, p)| *p)
            .collect();
        if mine.is_empty() {
            continue;
        }
        layers.push(Layer {
            paint: paint_of(style)?,
            width: Some((width * matrix.scale()).max(20.0)),
            pieces: mine,
        });
    }
    Some(layers)
}

/// What sits at one depth of a first frame.
#[derive(Clone, Copy)]
struct Placed {
    character: u16,
    matrix: Matrix,
    tint: Tint,
}

/// The first frame of a tag stream: what is placed, back to front. `None`
/// when a placement masks, or cannot be read.
fn first_frame(bytes: &[u8], tags: &[super::Tag]) -> Option<Vec<Placed>> {
    let mut depths: HashMap<u16, Placed> = HashMap::new();
    for tag in tags {
        let body = bytes.get(tag.body.clone())?;
        let mut r = Reader {
            bytes: body,
            bit: 0,
        };
        let (flags, depth) = match tag.code {
            SHOW_FRAME | END => break,
            PLACE_OBJECT => {
                let character = r.u16()?;
                let depth = r.u16()?;
                let matrix = r.matrix()?;
                depths.insert(
                    depth,
                    Placed {
                        character,
                        matrix,
                        tint: Tint::NONE,
                    },
                );
                continue;
            }
            PLACE_OBJECT_2 => {
                let flags = r.u8()?;
                let depth = r.u16()?;
                (flags, depth)
            }
            PLACE_OBJECT_3 => {
                let flags = r.u8()?;
                let more = r.u8()?;
                let depth = r.u16()?;
                if more & 0x08 != 0 || (more & 0x10 != 0 && flags & 0x02 != 0) {
                    r.string()?;
                }
                (flags, depth)
            }
            _ => continue,
        };
        // A mask (clip depth).
        if flags & 0x40 != 0 {
            return None;
        }
        let character = if flags & 0x02 != 0 {
            Some(r.u16()?)
        } else {
            None
        };
        // A placement cut short where its matrix would be (as hand-made
        // movies have them) places as it is.
        let matrix = if flags & 0x04 != 0 && r.bit / 8 < body.len() {
            Some(r.matrix()?)
        } else {
            None
        };
        let tint = if flags & 0x08 != 0 && r.bit / 8 < body.len() {
            Some(r.tint()?)
        } else {
            None
        };
        let entry = match (flags & 0x01 != 0, character) {
            (_, Some(character)) => Placed {
                character,
                matrix: matrix.unwrap_or(Matrix::IDENTITY),
                tint: tint.unwrap_or(Tint::NONE),
            },
            (true, None) => {
                let mut was = *depths.get(&depth)?;
                if let Some(m) = matrix {
                    was.matrix = m;
                }
                if let Some(t) = tint {
                    was.tint = t;
                }
                was
            }
            (false, None) => continue,
        };
        depths.insert(depth, entry);
    }
    let mut placed: Vec<(u16, Placed)> = depths.into_iter().collect();
    placed.sort_unstable_by_key(|(depth, _)| *depth);
    Some(placed.into_iter().map(|(_, p)| p).collect())
}

impl Movie<'_> {
    /// The picture of the sprite exported as `class`. `None` when the movie
    /// has no such class, or the sprite places what this module does not
    /// draw.
    #[must_use]
    pub fn picture(&self, class: &[u8]) -> Option<Picture> {
        let (id, _) = self
            .classes()?
            .into_iter()
            .find(|(_, name)| *name == class)?;
        let mut layers = Vec::new();
        self.character(id, &Matrix::IDENTITY, &Tint::NONE, 0, &mut layers)?;
        Some(Picture { layers })
    }

    fn character(
        &self,
        id: u16,
        matrix: &Matrix,
        tint: &Tint,
        depth: u32,
        out: &mut Vec<Layer>,
    ) -> Option<()> {
        if depth > DEEPEST {
            return None;
        }
        let tag = self.tags.iter().find(|tag| {
            matches!(
                tag.code,
                DEFINE_SHAPE | DEFINE_SHAPE_2 | DEFINE_SHAPE_3 | DEFINE_SHAPE_4 | DEFINE_SPRITE
            ) && self
                .bytes
                .get(tag.body.clone())
                .and_then(|body| u16_at(body, 0))
                == Some(id)
        })?;
        let body = self.bytes.get(tag.body.clone())?;
        let version = match tag.code {
            DEFINE_SHAPE => 1,
            DEFINE_SHAPE_2 => 2,
            DEFINE_SHAPE_3 => 3,
            DEFINE_SHAPE_4 => 4,
            _ => {
                let own = tags(body, 4..body.len())?;
                for placed in first_frame(body, &own)? {
                    self.character(
                        placed.character,
                        &matrix.after(&placed.matrix),
                        &tint.after(&placed.tint),
                        depth + 1,
                        out,
                    )?;
                }
                return Some(());
            }
        };
        out.extend(shape_layers(body, version, matrix, tint)?);
        Some(())
    }
}
