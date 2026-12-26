//! 도형 목록을 삼각형 한 덩어리로 바꿔 그린다.
use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::ScalingMode,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    sprite::Anchor,
    sprite_render::AlphaMode2d,
};
use gt_core::Button;
use gt_view::{Align, HEIGHT, Options, Shape, WIDTH};

use crate::{Game, SPEEDS, overlay};

#[derive(Component)]
pub struct Canvas;
#[derive(Component)]
pub struct Label;
#[derive(Resource)]
pub struct Face(Handle<Font>);

const FONT: &[u8] = include_bytes!("../../../assets/font/GowunDodum-subset.ttf");
/// 글자를 크게 만든 뒤 줄여, 큰 창에서도 흐려지지 않게 한다.
const SHARP: f32 = 2.0;

fn empty() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
    .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: WIDTH,
                min_height: HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
    commands.spawn((
        Canvas,
        Mesh2d(meshes.add(empty())),
        MeshMaterial2d(mats.add(ColorMaterial {
            alpha_mode: AlphaMode2d::Blend,
            ..default()
        })),
        bevy::camera::visibility::NoFrustumCulling,
    ));
    commands.insert_resource(Face(fonts.add(Font::from_bytes(FONT.to_vec()))));
}

#[derive(Default)]
struct Tris {
    pos: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Tris {
    fn fan(&mut self, pts: impl Iterator<Item = [f32; 2]>, c: gt_view::Color) {
        let [r, g, b, a] = c.0;
        let c = Color::srgba(r, g, b, a).to_linear().to_f32_array();
        let base = self.pos.len() as u32;
        for [x, y] in pts {
            self.pos.push([x - WIDTH / 2.0, HEIGHT / 2.0 - y, 0.0]);
            self.col.push(c);
        }
        for i in base + 1..(self.pos.len() as u32).saturating_sub(1) {
            self.idx.extend([base, i, i + 1]);
        }
    }

    fn add(&mut self, s: &Shape) {
        match s {
            Shape::Poly(p, c) => self.fan(p.iter().copied(), *c),
            Shape::Circle([x, y], r, c) => {
                let n = (12.0 + r * 0.5).min(64.0) as i32;
                self.fan(
                    (0..n).map(|i| {
                        let a = TAU * i as f32 / n as f32;
                        [x + r * a.cos(), y + r * a.sin()]
                    }),
                    *c,
                );
            }
            Shape::Line(a, b, w, c) => {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l = dx.hypot(dy).max(0.001);
                let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
                let q = [
                    [a[0] + nx, a[1] + ny],
                    [b[0] + nx, b[1] + ny],
                    [b[0] - nx, b[1] - ny],
                    [a[0] - nx, a[1] - ny],
                ];
                self.fan(q.into_iter(), *c);
            }
            Shape::Text { .. } => {}
        }
    }
}

type LabelParts<'a> = (
    Entity,
    &'a mut Text2d,
    &'a mut TextFont,
    &'a mut TextColor,
    &'a mut Anchor,
    &'a mut Transform,
);

pub fn paint(
    g: Res<Game>,
    face: Res<Face>,
    canvas: Single<&Mesh2d, With<Canvas>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut labels: Query<LabelParts, With<Label>>,
    mut commands: Commands,
) {
    let alpha = g.alpha();
    let o = Options {
        ui: !g.covered(),
        camera: Some(g.cam),
        boxes: g.boxes,
        boss_flash: g.boss_flash,
        player_flash: g.player_flash,
        keys: Button::ALL.map(|b| g.keys.label(b).to_string()),
        ..default()
    };
    let mut scene = gt_view::draw(&g.s.content, &g.s.prev, &g.s.cur, alpha, &o);
    if let Some(gh) = g.s.ghost.as_ref().filter(|x| !x.done()) {
        gt_view::ghost(&mut scene, &g.s.content, &gh.prev, &gh.cur, alpha, g.cam);
    }
    for p in &g.pops {
        let up = p.age * 46.0;
        let (size, col) = if p.big {
            (24.0, gt_view::Color::hex(0xff_c4_5e))
        } else {
            (18.0, gt_view::Color::hex(0xff_ff_ff))
        };
        let fade = (1.6 - p.age * 2.0).clamp(0.0, 1.0);
        scene.text(
            p.x - g.cam[0],
            gt_view::sy(p.y) + g.cam[1] - up,
            size,
            Align::Center,
            col.a(fade),
            &p.text,
        );
    }
    let look = overlay::Look {
        speed: SPEEDS[g.speed],
        paused: g.paused,
        help: g.help,
        keys: &g.keys,
        setting: g.setting,
        setup: g.setup,
        review: g.review,
        records: g.records.as_ref(),
        lab: g.lab.open.then_some(&g.lab),
        note: &g.note,
    };
    overlay::draw(&mut scene, &g.s, &look);

    let mut t = Tris::default();
    scene.shapes.iter().for_each(|s| t.add(s));
    if let Some(mut m) = meshes.get_mut(&canvas.0) {
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, t.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, t.col);
        m.insert_indices(Indices::U32(t.idx));
    }

    let mut want = scene.shapes.iter().filter_map(|s| match s {
        Shape::Text {
            at,
            size,
            align,
            color,
            text,
        } => Some((*at, *size, *align, *color, text)),
        _ => None,
    });
    let look_of = |at: [f32; 2], align: Align, c: gt_view::Color| {
        let anchor = match align {
            Align::Left => Anchor::CENTER_LEFT,
            Align::Center => Anchor::CENTER,
            Align::Right => Anchor::CENTER_RIGHT,
        };
        let tf = Transform::from_xyz(at[0] - WIDTH / 2.0, HEIGHT / 2.0 - at[1], 1.0)
            .with_scale(Vec3::splat(1.0 / SHARP));
        let [r, g, b, a] = c.0;
        (anchor, tf, TextColor(Color::srgba(r, g, b, a)))
    };
    for (e, mut text, mut font, mut color, mut anchor, mut tf) in &mut labels {
        let Some((at, size, align, c, s)) = want.next() else {
            commands.entity(e).despawn();
            continue;
        };
        let (a, t, col) = look_of(at, align, c);
        if text.0 != *s {
            text.0.clone_from(s);
        }
        let fs = FontSize::Px(size * SHARP);
        if font.font_size != fs {
            font.font_size = fs;
        }
        color.set_if_neq(col);
        anchor.set_if_neq(a);
        tf.set_if_neq(t);
    }
    for (at, size, align, c, s) in want {
        let (a, t, col) = look_of(at, align, c);
        let font = TextFont {
            font: face.0.clone().into(),
            font_size: FontSize::Px(size * SHARP),
            ..default()
        };
        commands.spawn((Label, Text2d::new(s.clone()), font, col, a, t));
    }
}
