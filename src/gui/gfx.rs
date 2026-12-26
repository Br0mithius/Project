//! Small shaders on egui's own OpenGL (WebGL in the browser): a rectangle filled by a
//! fragment shader, drawn in place among egui's other shapes. A `Shader` is the text of one
//! function, `vec4 shade(vec2 p)`; everything around it (versions, uniforms, noise and cel
//! helpers) is `HEAD`. Colours are premultiplied, as egui's are.
//!
//! A shader that won't compile on some driver draws nothing and says so once in the log,
//! so whatever is painted under it must look right on its own.

use eframe::egui;
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext as _};
use egui::{Color32, Painter, Rect, Shape, Vec2, pos2, vec2};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Shader {
    /// Names the compiled program: one per shader.
    pub id: &'static str,
    pub body: &'static str,
}

/// One shaded rectangle.
#[derive(Clone, Copy)]
pub struct Quad {
    pub rect: Rect,
    /// Rounded corners (`u_radius`); the head doesn't cut them, `shade` may (`rounded`).
    pub radius: f32,
    /// `u_a`, `u_b`, `u_c`.
    pub colors: [Color32; 3],
    /// `u_p` and `u_q`: whatever the shader needs.
    pub params: [f32; 4],
    pub more: [f32; 4],
    /// Seconds (`u_time`). Hold it still for no motion.
    pub time: f32,
}

const VERTEX: &str = "
IN vec2 a_pos;
OUT vec2 v_uv;
uniform vec4 u_rect; // the quad inside the viewport, in clip space: x0, y0, x1, y1
void main() {
    v_uv = a_pos;
    gl_Position = vec4(mix(u_rect.x, u_rect.z, a_pos.x), mix(u_rect.y, u_rect.w, a_pos.y), 0.0, 1.0);
}
";

/// What every `shade` can use. `p` is in points from the quad's top left corner.
const HEAD: &str = "
IN vec2 v_uv;
uniform vec2 u_size;
uniform float u_radius;
uniform float u_time;
uniform vec4 u_a;
uniform vec4 u_b;
uniform vec4 u_c;
uniform vec4 u_p;
uniform vec4 u_q;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int k = 0; k < 4; k++) {
        s += a * noise(p);
        p = p * 2.03 + vec2(17.1, 9.2);
        a *= 0.5;
    }
    return s;
}
// Flat steps with a narrow soft edge: the cel look.
float bands(float x, float n) {
    float y = x * n;
    return (floor(y) + smoothstep(0.42, 0.58, fract(y))) / n;
}
// Distance to a rounded box centred on 0 with half size h: negative inside.
float box(vec2 p, vec2 h, float r) {
    vec2 q = abs(p) - h + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
// 1 inside the quad's rounded shape.
float rounded(vec2 p) {
    return 1.0 - smoothstep(-0.6, 0.6, box(p - 0.5 * u_size, 0.5 * u_size, u_radius));
}
vec4 paint(vec3 c, float a) { return vec4(c * a, a); }
";

const MAIN: &str = "
void main() { FRAG = shade(v_uv * u_size); }
";

struct Program {
    program: glow::Program,
    vao: glow::VertexArray,
}

thread_local! {
    /// Compiled on first use (egui paints on one thread); None: it didn't compile.
    static PROGRAMS: RefCell<HashMap<&'static str, Option<Program>>> = RefCell::default();
}

/// GLSL for every version egui runs on: `IN`, `OUT` and `FRAG` stand for what each calls them.
fn source(v: ShaderVersion, vertex: bool, body: &str) -> String {
    let new = v.is_new_shader_interface();
    let precision = if v.is_embedded() { "precision highp float;\n" } else { "" };
    let names = match (vertex, new) {
        (true, true) => "#define IN in\n#define OUT out\n",
        (true, false) => "#define IN attribute\n#define OUT varying\n",
        (false, true) => "#define IN in\nout vec4 f_color;\n#define FRAG f_color\n",
        (false, false) => "#define IN varying\n#define FRAG gl_FragColor\n",
    };
    format!("{}{precision}{names}{body}", v.version_declaration())
}

fn compile(gl: &glow::Context, shader: &Shader) -> Result<Program, String> {
    let v = ShaderVersion::get(gl);
    // Safety: plain GL calls on egui's current context, every object made here.
    #[allow(unsafe_code)]
    unsafe {
        let program = gl.create_program()?;
        let mut parts = Vec::new();
        for (kind, text) in [
            (glow::VERTEX_SHADER, source(v, true, VERTEX)),
            (glow::FRAGMENT_SHADER, source(v, false, &[HEAD, shader.body, MAIN].concat())),
        ] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, &text);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(gl.get_shader_info_log(s));
            }
            gl.attach_shader(program, s);
            parts.push(s);
        }
        gl.bind_attrib_location(program, 0, "a_pos");
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        for s in parts {
            gl.detach_shader(program, s);
            gl.delete_shader(s);
        }
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        // A unit square as a strip.
        let corners: Vec<u8> = [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0].iter().flat_map(|x| x.to_ne_bytes()).collect();
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &corners, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
        gl.bind_vertex_array(None);
        Ok(Program { program, vao })
    }
}

fn draw(gl: &glow::Context, shader: &'static Shader, q: &Quad, clip: [f32; 4]) {
    PROGRAMS.with_borrow_mut(|all| {
        let made = all.entry(shader.id).or_insert_with(|| {
            compile(gl, shader)
                .map_err(|e| {
                    let text = format!("shader {} left out: {e}", shader.id);
                    #[cfg(target_arch = "wasm32")]
                    web_sys::console::warn_1(&text.into());
                    #[cfg(not(target_arch = "wasm32"))]
                    eprintln!("{text}");
                })
                .ok()
        });
        let Some(p) = made else { return };
        // Safety: as above; egui sets its own state again after a callback.
        #[allow(unsafe_code)]
        unsafe {
            gl.use_program(Some(p.program));
            let at = |name: &str| gl.get_uniform_location(p.program, name);
            let four = |name: &str, v: [f32; 4]| gl.uniform_4_f32(at(name).as_ref(), v[0], v[1], v[2], v[3]);
            four("u_rect", clip);
            four("u_p", q.params);
            four("u_q", q.more);
            for (name, c) in ["u_a", "u_b", "u_c"].iter().zip(q.colors) {
                four(name, c.to_array().map(|x| x as f32 / 255.0));
            }
            gl.uniform_2_f32(at("u_size").as_ref(), q.rect.width(), q.rect.height());
            gl.uniform_1_f32(at("u_radius").as_ref(), q.radius);
            gl.uniform_1_f32(at("u_time").as_ref(), q.time);
            gl.bind_vertex_array(Some(p.vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
        }
    });
}

/// Fills a rectangle with a shader, at this place in the painting order.
pub fn quad(painter: &Painter, shader: &'static Shader, q: Quad) {
    let seen = q.rect.intersect(painter.clip_rect());
    if !seen.is_positive() {
        return;
    }
    // The viewport is the part on screen; the quad lies in it where it would be uncut.
    let r = q.rect;
    let x = |v: f32| 2.0 * (v - seen.min.x) / seen.width() - 1.0;
    let y = |v: f32| 1.0 - 2.0 * (v - seen.min.y) / seen.height();
    let clip = [x(r.min.x), y(r.min.y), x(r.max.x), y(r.max.y)];
    painter.add(Shape::Callback(egui::PaintCallback {
        rect: seen,
        callback: Arc::new(CallbackFn::new(move |_, p| draw(p.gl(), shader, &q, clip))),
    }));
}

/// The ground behind a page or the table: slow clouds in flat steps with inked edges, a few
/// stars, and print dots in the shade. `a` is the deep colour, `b` the clouds, `c` the light.
static BACKDROP: Shader = Shader {
    id: "backdrop",
    body: "
vec4 shade(vec2 p) {
    vec2 q = p / 420.0;
    float t = u_time * 0.02;
    float warp = noise(q * 1.3 + vec2(t, -t));
    float n = fbm(q * 1.6 + 1.4 * warp + vec2(-t, t * 0.6));
    vec2 uv = p / u_size;
    // The light: a pool in the middle, falling off to the corners.
    float pool = 1.0 - length((uv - vec2(0.5, u_p.x)) * vec2(1.25, 1.55));
    float v = clamp(n * 0.75 + pool * 0.42 - 0.12, 0.0, 1.0);
    float b = bands(v, 5.0);
    vec3 c = mix(u_a.rgb, u_b.rgb, smoothstep(0.1, 0.75, b));
    c = mix(c, u_c.rgb, smoothstep(0.62, 1.0, b) * 0.35);
    // An inked line where one step meets the next.
    float e = abs(fract(v * 5.0) - 0.5);
    c *= 1.0 - 0.22 * (1.0 - smoothstep(0.02, 0.07, e)) * step(0.2, v);
    // Print dots, bigger where it is darker.
    vec2 g = mat2(0.707, -0.707, 0.707, 0.707) * p / 7.0;
    float d = length(fract(g) - 0.5);
    c *= 1.0 - 0.10 * (1.0 - smoothstep(0.0, 0.08, d - 0.34 * (1.0 - v)));
    // Stars.
    vec2 cell = floor(p / 46.0);
    float h = hash(cell);
    vec2 at = vec2(hash(cell + 3.1), hash(cell + 7.7)) * 0.8 + 0.1;
    float star = 1.0 - smoothstep(0.0, 1.6, length(fract(p / 46.0) * 46.0 - at * 46.0));
    c += u_c.rgb * star * step(0.86, h) * (0.35 + 0.35 * sin(u_time * 1.5 + h * 90.0)) * (1.0 - pool);
    return paint(c, 1.0) * u_p.y;
}
",
};

/// The colours of a backdrop.
#[derive(Clone, Copy)]
pub struct Scene {
    pub deep: Color32,
    pub cloud: Color32,
    pub light: Color32,
    /// Where the light falls, from the top (0) to the bottom (1).
    pub focus: f32,
}

impl Scene {
    /// Behind the app's pages: dark and quiet, for text on top.
    pub const MENU: Scene = Scene {
        deep: Color32::from_rgb(11, 13, 26),
        cloud: Color32::from_rgb(27, 31, 60),
        light: Color32::from_rgb(70, 82, 150),
        focus: 0.15,
    };
    /// The card table.
    pub const TABLE: Scene = Scene {
        deep: Color32::from_rgb(12, 12, 32),
        cloud: Color32::from_rgb(58, 42, 112),
        light: Color32::from_rgb(96, 170, 235),
        focus: 0.52,
    };
}

/// The animated ground of a page (flat colours where shaders don't run).
pub fn backdrop(painter: &Painter, rect: Rect, s: Scene, time: f32) {
    let mut m = egui::Mesh::default();
    let mid = super::theme::mix(s.deep, s.cloud, 0.45);
    for (y, c) in [(0.0, s.deep), (s.focus, mid), (1.0, s.deep)] {
        for x in [rect.min.x, rect.max.x] {
            m.colored_vertex(pos2(x, egui::lerp(rect.min.y..=rect.max.y, y)), c);
        }
    }
    for k in [0, 2] {
        m.add_triangle(k, k + 1, k + 2);
        m.add_triangle(k + 1, k + 2, k + 3);
    }
    painter.add(m);
    quad(painter, &BACKDROP, Quad {
        rect,
        radius: 0.0,
        colors: [s.deep, s.cloud, s.light],
        params: [s.focus, 1.0, 0.0, 0.0],
        more: [0.0; 4],
        time,
    });
}

/// Living light around a card: tongues of colour that lick outward from its edge.
/// u_p: the margin around the card, its angle (radians), the strength; u_q: half its size.
static AURA: Shader = Shader {
    id: "aura",
    body: "
vec4 shade(vec2 p) {
    vec2 c = p - 0.5 * u_size;
    float s = sin(-u_p.y), k = cos(u_p.y);
    c = mat2(k, s, -s, k) * c;
    float d = box(c, u_q.xy, u_radius);
    float a = atan(c.y, c.x);
    float lick = noise(vec2(a * 5.0 + u_time * 0.9, u_time * 1.4)) * 0.6
               + noise(vec2(a * 13.0 - u_time * 1.3, u_time * 2.1)) * 0.4;
    float reach = u_p.x * (0.42 + 0.5 * lick);
    float core = 1.0 - smoothstep(1.4, 2.4, d);
    float mid = 1.0 - smoothstep(reach * 0.45, reach * 0.45 + 1.2, d);
    float out_ = 1.0 - smoothstep(reach, reach + 1.6, d);
    float alpha = max(core, max(mid * 0.55, out_ * 0.25)) * smoothstep(-1.5, 0.0, d) * u_p.z;
    vec3 col = mix(u_a.rgb, vec3(1.0), core * 0.45);
    return paint(col, alpha);
}
",
};

/// The glow of a card that can act. `time` still: a steady outline.
pub fn aura(painter: &Painter, card: Rect, radius: f32, angle: f32, color: Color32, strength: f32, time: f32) {
    let pad = (card.width() * 0.16).clamp(6.0, 16.0);
    // Room for the card turned by `angle`.
    let (s, c) = (angle.sin().abs(), angle.cos().abs());
    let h: Vec2 = card.size() * 0.5;
    let half = vec2(h.x * c + h.y * s, h.x * s + h.y * c);
    let rect = Rect::from_center_size(card.center(), 2.0 * (half + Vec2::splat(pad)));
    quad(painter, &AURA, Quad {
        rect,
        radius,
        colors: [color, Color32::TRANSPARENT, Color32::TRANSPARENT],
        params: [pad, angle, strength, 0.0],
        more: [h.x, h.y, 0.0, 0.0],
        time,
    });
}
