//! Прежние описания зверя. Файлы игроков открываются и после того, как описание стало другим.
use crate::genome::{Genome, Node};
use crate::plan::{EXTRA, End, Hide, Limb, Mid, Piece, Tag};
use glam::{Vec2, Vec3};
use serde::Deserialize;

/// Формат 3: у ноги и руки ровно один сустав между телом и щиколоткой.
#[derive(Deserialize)]
pub struct Genome3 {
    nodes: Vec<Node>,
    chest: u8,
    hip: u8,
    tone: f32,
    pieces: Vec<Piece3>,
    hide: Hide,
}

#[derive(Deserialize)]
struct Piece3 {
    look: u8,
    on: u8,
    u: f32,
    dir: Vec3,
    out: f32,
    twin: bool,
    size: f32,
    spin: f32,
    lean: Vec2,
    tune: [f32; 4],
    tint: [u8; 3],
    limb: Option<Limb3>,
}

#[derive(Deserialize)]
struct Limb3 {
    stand: bool,
    end: End,
    thick: f32,
    thin: f32,
    reach: Vec3,
    upper: f32,
    straight: f32,
    bend: f32,
    meta: f32,
    heel: f32,
    toes: u8,
    foot: f32,
    claw: f32,
}

impl From<Genome3> for Genome {
    fn from(g: Genome3) -> Genome {
        Genome { nodes: g.nodes, chest: g.chest, hip: g.hip, tone: g.tone, pieces: g.pieces.into_iter().map(Piece::from).collect(), hide: g.hide }
    }
}

impl From<Piece3> for Piece {
    fn from(p: Piece3) -> Piece {
        Piece {
            look: p.look, on: p.on, u: p.u, dir: p.dir, out: p.out, twin: p.twin, size: p.size, spin: p.spin, lean: p.lean, tune: p.tune, tint: p.tint,
            limb: p.limb.map(Limb::from), tag: Tag(0),
        }
    }
}

impl From<Limb3> for Limb {
    fn from(l: Limb3) -> Limb {
        Limb {
            stand: l.stand, end: l.end, thick: l.thick, thin: l.thin, reach: l.reach, upper: l.upper, straight: l.straight, bend: l.bend, meta: l.meta,
            heel: l.heel, toes: l.toes, foot: l.foot, claw: l.claw, extra: 0, mids: [Mid::NONE; EXTRA],
        }
    }
}
