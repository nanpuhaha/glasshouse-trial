#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f32; 4]);

impl Color {
    pub const fn hex(v: u32) -> Self {
        Color([
            ((v >> 16) & 255) as f32 / 255.0,
            ((v >> 8) & 255) as f32 / 255.0,
            (v & 255) as f32 / 255.0,
            1.0,
        ])
    }
    pub const fn a(self, a: f32) -> Self {
        let [r, g, b, _] = self.0;
        Color([r, g, b, a])
    }
    pub fn mix(self, o: Color, t: f32) -> Self {
        Color(std::array::from_fn(|i| {
            self.0[i] + (o.0[i] - self.0[i]) * t
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// 화면 좌표는 왼쪽 위가 0,0이고 1280x720이다.
#[derive(Clone, Debug)]
pub enum Shape {
    /// 볼록한 다각형만 넣는다.
    Poly(Vec<[f32; 2]>, Color),
    Circle([f32; 2], f32, Color),
    Line([f32; 2], [f32; 2], f32, Color),
    /// 위치는 글자의 세로 가운데.
    Text {
        at: [f32; 2],
        size: f32,
        align: Align,
        color: Color,
        text: String,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub shapes: Vec<Shape>,
}

impl Scene {
    pub fn poly(&mut self, p: &[[f32; 2]], c: Color) {
        self.shapes.push(Shape::Poly(p.to_vec(), c));
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.poly(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], c);
    }
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: Color) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + h - t, w, t, c);
        self.rect(x, y + t, t, h - 2.0 * t, c);
        self.rect(x + w - t, y + t, t, h - 2.0 * t, c);
    }
    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.shapes.push(Shape::Circle([x, y], r, c));
    }
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Color) {
        self.shapes.push(Shape::Line(a, b, w, c));
    }
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        align: Align,
        c: Color,
        t: impl Into<String>,
    ) {
        self.shapes.push(Shape::Text {
            at: [x, y],
            size,
            align,
            color: c,
            text: t.into(),
        });
    }
}
