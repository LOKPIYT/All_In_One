//! Liquid glass drawn by a fragment shader: refraction, color dispersion, frost and rim light.
use eframe::egui::{self, Painter, Rect, Shape};
use eframe::egui_glow::CallbackFn;
use eframe::glow::{self, HasContext};
use std::sync::Arc;

const MARGIN: f32 = 28.0; // room around the glass for its shadow

const VERTEX: &str = r#"#version 330 core
out vec2 v_uv;
void main() {
    vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    v_uv = vec2(p.x, 1.0 - p.y);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}"#;

const FRAGMENT: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 color;
uniform sampler2D background;
uniform vec4 area;      // callback rect: x, y, width, height (points)
uniform vec2 origin, frame;  // window position and desktop size, in desktop pixels
uniform float scale, screen_h, bevel_max, strength;
uniform float opacity, radius, margin, glow, blur, gain, lift, shade, zoom;

float sdf(vec2 p, vec2 half_size) {
    vec2 q = abs(p) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

// Frosted sample: mipmap softness plus a golden-angle spiral of taps.
vec3 frost(vec2 at) {
    vec3 sum = vec3(0.0);
    float lod = max(log2(blur * scale * 0.2), 0.0);
    for (int i = 0; i < 24; i++) {
        float r = sqrt((float(i) + 0.5) / 24.0) * blur;
        float a = float(i) * 2.39996;
        vec2 uv = (origin + (at + r * vec2(cos(a), sin(a))) * scale) / frame;
        sum += textureLod(background, uv, lod).bgr; // captured as BGRA
    }
    return sum / 24.0;
}

void main() {
    // Window position in points, from the pixel itself. (v_uv breaks when the pane touches the
    // window edge, because the drawing rectangle is then cut down to the window.)
    vec2 pos = vec2(gl_FragCoord.x, screen_h - gl_FragCoord.y) / scale;
    vec2 center = area.xy + area.zw * 0.5;
    vec2 half_size = area.zw * 0.5 - margin;
    vec2 p = pos - center;
    float d = sdf(p, half_size);
    float inside = 1.0 - smoothstep(-0.7, 0.7, d);
    float s = max(sdf(p - vec2(0.0, 7.0), half_size), 0.0);
    float shadow = shade * exp(-s * s / 170.0);

    vec2 n = normalize(vec2(sdf(p + vec2(0.5, 0.0), half_size) - sdf(p - vec2(0.5, 0.0), half_size),
                            sdf(p + vec2(0.0, 0.5), half_size) - sdf(p - vec2(0.0, 0.5), half_size)) + 1e-5);
    float bevel = min(half_size.y, bevel_max);
    float t = clamp(1.0 + d / bevel, 0.0, 1.0);          // 0 in the middle, 1 at the edge
    float bend = (1.0 - sqrt(max(1.0 - t * t, 0.0)));    // convex lens profile
    vec2 base = center + p * zoom;
    vec2 push = n * bend * strength;
    vec3 glass = vec3(frost(base + push * 1.12).r, frost(base + push).g, frost(base + push * 0.88).b);
    glass = mix(vec3(dot(glass, vec3(0.299, 0.587, 0.114))), glass, 1.4); // richer color
    glass = glass * gain + lift + glow * 0.07;

    vec2 light = normalize(vec2(-0.5, -0.87));
    float facing = dot(n, light);
    float rim = smoothstep(-2.4, -0.4, d);
    glass += rim * (0.18 + 0.75 * pow(abs(facing), 2.5));
    glass += pow(t, 4.0) * (0.13 * max(facing, 0.0) + 0.07 * max(-facing, 0.0));

    // premultiplied alpha
    color = vec4(glass * inside, inside + shadow * (1.0 - inside)) * opacity;
}"#;

/// How a pane looks: frost radius, brightness of what is behind, white lift, shadow, magnification.
#[derive(Clone, Copy)]
pub struct Style {
    pub blur: f32,
    pub gain: f32,
    pub lift: f32,
    pub shade: f32,
    pub zoom: f32,
    pub bevel: f32,
    pub bend: f32,
    pub opacity: f32,
}

pub const PANEL: Style = Style { blur: 9.0, gain: 0.62, lift: 0.04, shade: 0.0, zoom: 1.0, bevel: 44.0, bend: 85.0, opacity: 1.0 };
pub const BUTTON: Style = Style { blur: 2.5, gain: 0.74, lift: 0.09, shade: 0.38, zoom: 0.9, bevel: 26.0, bend: 60.0, opacity: 1.0 };
pub const TRACK: Style = Style { blur: 7.0, gain: 0.5, lift: 0.03, shade: 0.2, zoom: 1.0, bevel: 14.0, bend: 24.0, opacity: 1.0 };

#[derive(Clone, Copy)]
pub struct Glass {
    program: glow::Program,
    vao: glow::VertexArray,
    texture: glow::Texture,
    /// Window origin x, y (relative to the picture), pixels per point, desktop width, height.
    pub view: [f32; 5],
}

impl Glass {
    pub fn new(gl: &glow::Context) -> Self {
        unsafe {
            let program = gl.create_program().expect("program");
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind).expect("shader");
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                assert!(gl.get_shader_compile_status(shader), "{}", gl.get_shader_info_log(shader));
                gl.attach_shader(program, shader);
            }
            gl.link_program(program);
            assert!(gl.get_program_link_status(program), "{}", gl.get_program_info_log(program));

            let texture = gl.create_texture().expect("texture");
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            let vao = gl.create_vertex_array().expect("vao");
            let me = Self { program, vao, texture, view: [0.0, 0.0, 1.0, 1.0, 1.0] };
            me.upload(gl, 1, 1, &[40, 34, 32, 255]); // dark until the first capture
            me
        }
    }

    /// Replaces what the glass sees behind itself (BGRA).
    pub fn upload(&self, gl: &glow::Context, w: i32, h: i32, pixels: &[u8]) {
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0,
                glow::RGBA, glow::UNSIGNED_BYTE, Some(pixels),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
        }
    }

    /// Paints a glass shape over `r`. Text drawn afterwards sits on top of it.
    pub fn paint(&self, painter: &Painter, r: Rect, radius: f32, glow: f32, style: Style) {
        painter.add(self.shape(r, radius, glow, style));
    }

    /// The glass shape itself, so it can be put into a reserved slot (`painter.set`).
    pub fn shape(&self, r: Rect, radius: f32, glow: f32, style: Style) -> Shape {
        let me = *self;
        let area = r.expand(MARGIN);
        let callback = CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            unsafe {
                gl.use_program(Some(me.program));
                gl.bind_vertex_array(Some(me.vao));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(me.texture));
                let at = |name| gl.get_uniform_location(me.program, name);
                gl.uniform_1_i32(at("background").as_ref(), 0);
                gl.uniform_4_f32(at("area").as_ref(), area.left(), area.top(), area.width(), area.height());
                gl.uniform_2_f32(at("origin").as_ref(), me.view[0], me.view[1]);
                gl.uniform_1_f32(at("scale").as_ref(), me.view[2]);
                gl.uniform_1_f32(at("screen_h").as_ref(), info.screen_size_px[1] as f32);
                gl.uniform_2_f32(at("frame").as_ref(), me.view[3], me.view[4]);
                gl.uniform_1_f32(at("radius").as_ref(), radius);
                gl.uniform_1_f32(at("margin").as_ref(), MARGIN);
                gl.uniform_1_f32(at("opacity").as_ref(), style.opacity);
                gl.uniform_1_f32(at("glow").as_ref(), glow);
                for (name, value) in [
                    ("blur", style.blur),
                    ("gain", style.gain),
                    ("lift", style.lift),
                    ("shade", style.shade),
                    ("zoom", style.zoom),
                    ("bevel_max", style.bevel),
                    ("strength", style.bend),
                ] {
                    gl.uniform_1_f32(at(name).as_ref(), value);
                }
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
        });
        Shape::Callback(egui::PaintCallback { rect: area, callback: Arc::new(callback) })
    }
}
