//! Real-time GPU backdrop blur ("Liquid Glass") for floating bars on macOS (`eframe` + `glow`).

use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Stroke, Vec2};
use eframe::egui_glow;
use eframe::glow::{self, HasContext as _};
use std::sync::{Arc, Mutex, OnceLock};

const VERT_SRC: &str = r#"#version 150
out vec2 v_uv;
void main() {
    vec2 pos[3] = vec2[3](
        vec2(-1.0, -1.0),
        vec2( 3.0, -1.0),
        vec2(-1.0,  3.0)
    );
    v_uv = 0.5 * (pos[gl_VertexID] + 1.0);
    gl_Position = vec4(pos[gl_VertexID], 0.0, 1.0);
}
"#;

const FRAG_H_BLUR_SRC: &str = r#"#version 150
uniform sampler2D u_tex;
uniform vec2 u_texel_step;
uniform vec2 u_uv_scale;
uniform vec2 u_uv_min;
uniform vec2 u_uv_max;
in vec2 v_uv;
out vec4 o_color;

vec4 tap(vec2 uv) {
    return texture(u_tex, clamp(uv, u_uv_min, u_uv_max));
}

void main() {
    const float w0 = 0.14107;
    const float w1 = 0.13257;
    const float w2 = 0.11012;
    const float w3 = 0.08087;
    const float w4 = 0.05251;
    const float w5 = 0.03014;
    const float w6 = 0.01529;
    const float w7 = 0.00686;
    const float w8 = 0.00272;
    const float norm = w0 + 2.0 * (w1 + w2 + w3 + w4 + w5 + w6 + w7 + w8);

    vec2 base_uv = v_uv * u_uv_scale;
    vec4 acc = tap(base_uv) * w0;
    acc += (tap(base_uv + u_texel_step * 1.0) + tap(base_uv - u_texel_step * 1.0)) * w1;
    acc += (tap(base_uv + u_texel_step * 2.0) + tap(base_uv - u_texel_step * 2.0)) * w2;
    acc += (tap(base_uv + u_texel_step * 3.0) + tap(base_uv - u_texel_step * 3.0)) * w3;
    acc += (tap(base_uv + u_texel_step * 4.0) + tap(base_uv - u_texel_step * 4.0)) * w4;
    acc += (tap(base_uv + u_texel_step * 5.0) + tap(base_uv - u_texel_step * 5.0)) * w5;
    acc += (tap(base_uv + u_texel_step * 6.0) + tap(base_uv - u_texel_step * 6.0)) * w6;
    acc += (tap(base_uv + u_texel_step * 7.0) + tap(base_uv - u_texel_step * 7.0)) * w7;
    acc += (tap(base_uv + u_texel_step * 8.0) + tap(base_uv - u_texel_step * 8.0)) * w8;
    o_color = acc / norm;
}
"#;

const FRAG_V_GLASS_SRC: &str = r#"#version 150
uniform sampler2D u_blur_h;
uniform sampler2D u_orig;
uniform vec2 u_texel_step;
uniform vec2 u_uv_min;
uniform vec2 u_uv_max;
uniform vec2 u_pill_origin_in_crop;
uniform vec2 u_pill_size_px;
uniform vec2 u_tex_size_px;
uniform float u_radius_px;
uniform float u_ppp;
uniform float u_dark;
in vec2 v_uv;
out vec4 o_color;

float sd_rounded_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

vec3 saturate_color(vec3 c, float sat) {
    float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    return mix(vec3(luma), c, sat);
}

vec4 tap_blur(vec2 uv) {
    return texture(u_blur_h, clamp(uv, u_uv_min, u_uv_max));
}

void main() {
    vec2 local_px = v_uv * u_pill_size_px;
    vec2 half_sz = 0.5 * u_pill_size_px;
    bool is_rounded = u_radius_px > 0.5;
    float d = is_rounded ? sd_rounded_box(local_px - half_sz, half_sz, u_radius_px) : -10.0;
    float mask = is_rounded ? (1.0 - smoothstep(-0.75, 0.75, d)) : 1.0;
    if (mask <= 0.001) {
        discard;
    }

    vec2 crop_uv = (u_pill_origin_in_crop + local_px) / u_tex_size_px;

    const float w0 = 0.14107;
    const float w1 = 0.13257;
    const float w2 = 0.11012;
    const float w3 = 0.08087;
    const float w4 = 0.05251;
    const float w5 = 0.03014;
    const float w6 = 0.01529;
    const float w7 = 0.00686;
    const float w8 = 0.00272;
    const float norm = w0 + 2.0 * (w1 + w2 + w3 + w4 + w5 + w6 + w7 + w8);

    vec4 blurred = tap_blur(crop_uv) * w0;
    blurred += (tap_blur(crop_uv + u_texel_step * 1.0) + tap_blur(crop_uv - u_texel_step * 1.0)) * w1;
    blurred += (tap_blur(crop_uv + u_texel_step * 2.0) + tap_blur(crop_uv - u_texel_step * 2.0)) * w2;
    blurred += (tap_blur(crop_uv + u_texel_step * 3.0) + tap_blur(crop_uv - u_texel_step * 3.0)) * w3;
    blurred += (tap_blur(crop_uv + u_texel_step * 4.0) + tap_blur(crop_uv - u_texel_step * 4.0)) * w4;
    blurred += (tap_blur(crop_uv + u_texel_step * 5.0) + tap_blur(crop_uv - u_texel_step * 5.0)) * w5;
    blurred += (tap_blur(crop_uv + u_texel_step * 6.0) + tap_blur(crop_uv - u_texel_step * 6.0)) * w6;
    blurred += (tap_blur(crop_uv + u_texel_step * 7.0) + tap_blur(crop_uv - u_texel_step * 7.0)) * w7;
    blurred += (tap_blur(crop_uv + u_texel_step * 8.0) + tap_blur(crop_uv - u_texel_step * 8.0)) * w8;
    blurred /= norm;

    if (blurred.a > 0.01) {
        vec3 straight = clamp(blurred.rgb / blurred.a, 0.0, 1.0);
        straight = clamp(saturate_color(straight, u_dark > 0.5 ? 1.22 : 1.16), 0.0, 1.0);
        blurred.rgb = straight * blurred.a;
    }

    float from_top = clamp(1.0 - v_uv.y, 0.0, 1.0);
    float sheen = pow(1.0 - from_top, 2.2);

    vec3 tint_rgb;
    float tint_a;
    if (u_dark > 0.5) {
        tint_rgb = mix(vec3(0.085, 0.125, 0.188), vec3(0.18, 0.25, 0.36), 0.24 * sheen);
        tint_a = 0.64 + 0.06 * sheen;
    } else {
        tint_rgb = vec3(0.985, 0.992, 1.0);
        tint_a = 0.62 + 0.12 * sheen;
    }

    vec3 glass_rgb = tint_rgb * tint_a + blurred.rgb * (1.0 - tint_a);
    float glass_a = tint_a + blurred.a * (1.0 - tint_a);

    if (is_rounded) {
        float rim_inner = smoothstep(-2.0 * u_ppp, -0.5 * u_ppp, d);
        float rim_outer = 1.0 - smoothstep(-0.5 * u_ppp, 0.6 * u_ppp, d);
        float rim = rim_inner * rim_outer;
        float rim_top_bias = mix(0.25, 1.0, pow(1.0 - from_top, 1.4));
        vec3 rim_rgb = u_dark > 0.5 ? vec3(0.84, 0.92, 1.0) : vec3(1.0);
        float rim_a = (u_dark > 0.5 ? 0.24 : 0.68) * rim_top_bias * rim;

        glass_rgb = rim_rgb * rim_a + glass_rgb * (1.0 - rim_a);
        glass_a = rim_a + glass_a * (1.0 - rim_a);
    }

    vec4 orig = texture(u_orig, clamp(crop_uv, u_uv_min, u_uv_max));
    o_color = mix(orig, vec4(glass_rgb, glass_a), mask);
}
"#;

struct GlBlurPipeline {
    prog_h: glow::Program,
    prog_v: glow::Program,
    vao: glow::VertexArray,
    tex_orig: glow::Texture,
    tex_h: glow::Texture,
    fbo_h: glow::Framebuffer,
    cap_w: i32,
    cap_h: i32,
    loc_h_tex: Option<glow::UniformLocation>,
    loc_h_step: Option<glow::UniformLocation>,
    loc_h_uv_scale: Option<glow::UniformLocation>,
    loc_h_uv_min: Option<glow::UniformLocation>,
    loc_h_uv_max: Option<glow::UniformLocation>,
    loc_v_blur: Option<glow::UniformLocation>,
    loc_v_orig: Option<glow::UniformLocation>,
    loc_v_step: Option<glow::UniformLocation>,
    loc_v_uv_min: Option<glow::UniformLocation>,
    loc_v_uv_max: Option<glow::UniformLocation>,
    loc_v_pill_origin: Option<glow::UniformLocation>,
    loc_v_pill_size: Option<glow::UniformLocation>,
    loc_v_tex_size: Option<glow::UniformLocation>,
    loc_v_radius: Option<glow::UniformLocation>,
    loc_v_ppp: Option<glow::UniformLocation>,
    loc_v_dark: Option<glow::UniformLocation>,
}

enum PipelineSlot {
    Uninit,
    Ready(GlBlurPipeline),
    Failed,
}

static GL_PIPELINE: OnceLock<Mutex<PipelineSlot>> = OnceLock::new();

fn slot() -> &'static Mutex<PipelineSlot> {
    GL_PIPELINE.get_or_init(|| Mutex::new(PipelineSlot::Uninit))
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Option<glow::Program> {
    let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
    gl.shader_source(vs, vert_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        gl.delete_shader(vs);
        return None;
    }

    let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
    gl.shader_source(fs, frag_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        return None;
    }

    let prog = gl.create_program().ok()?;
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    gl.detach_shader(prog, vs);
    gl.detach_shader(prog, fs);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !gl.get_program_link_status(prog) {
        gl.delete_program(prog);
        return None;
    }
    Some(prog)
}

unsafe fn configure_linear_clamp_tex(gl: &glow::Context, tex: glow::Texture) {
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );
}

impl GlBlurPipeline {
    unsafe fn init(gl: &glow::Context) -> Option<Self> {
        let prog_h = compile_program(gl, VERT_SRC, FRAG_H_BLUR_SRC)?;
        let prog_v = match compile_program(gl, VERT_SRC, FRAG_V_GLASS_SRC) {
            Some(p) => p,
            None => {
                gl.delete_program(prog_h);
                return None;
            }
        };
        let vao = match gl.create_vertex_array() {
            Ok(v) => v,
            Err(_) => {
                gl.delete_program(prog_h);
                gl.delete_program(prog_v);
                return None;
            }
        };
        let (Ok(tex_orig), Ok(tex_h), Ok(fbo_h)) = (
            gl.create_texture(),
            gl.create_texture(),
            gl.create_framebuffer(),
        ) else {
            gl.delete_vertex_array(vao);
            gl.delete_program(prog_h);
            gl.delete_program(prog_v);
            return None;
        };

        configure_linear_clamp_tex(gl, tex_orig);
        configure_linear_clamp_tex(gl, tex_h);
        gl.bind_texture(glow::TEXTURE_2D, None);

        let loc_h_tex = gl.get_uniform_location(prog_h, "u_tex");
        let loc_h_step = gl.get_uniform_location(prog_h, "u_texel_step");
        let loc_h_uv_scale = gl.get_uniform_location(prog_h, "u_uv_scale");
        let loc_h_uv_min = gl.get_uniform_location(prog_h, "u_uv_min");
        let loc_h_uv_max = gl.get_uniform_location(prog_h, "u_uv_max");
        let loc_v_blur = gl.get_uniform_location(prog_v, "u_blur_h");
        let loc_v_orig = gl.get_uniform_location(prog_v, "u_orig");
        let loc_v_step = gl.get_uniform_location(prog_v, "u_texel_step");
        let loc_v_uv_min = gl.get_uniform_location(prog_v, "u_uv_min");
        let loc_v_uv_max = gl.get_uniform_location(prog_v, "u_uv_max");
        let loc_v_pill_origin = gl.get_uniform_location(prog_v, "u_pill_origin_in_crop");
        let loc_v_pill_size = gl.get_uniform_location(prog_v, "u_pill_size_px");
        let loc_v_tex_size = gl.get_uniform_location(prog_v, "u_tex_size_px");
        let loc_v_radius = gl.get_uniform_location(prog_v, "u_radius_px");
        let loc_v_ppp = gl.get_uniform_location(prog_v, "u_ppp");
        let loc_v_dark = gl.get_uniform_location(prog_v, "u_dark");

        Some(Self {
            prog_h,
            prog_v,
            vao,
            tex_orig,
            tex_h,
            fbo_h,
            cap_w: 0,
            cap_h: 0,
            loc_h_tex,
            loc_h_step,
            loc_h_uv_scale,
            loc_h_uv_min,
            loc_h_uv_max,
            loc_v_blur,
            loc_v_orig,
            loc_v_step,
            loc_v_uv_min,
            loc_v_uv_max,
            loc_v_pill_origin,
            loc_v_pill_size,
            loc_v_tex_size,
            loc_v_radius,
            loc_v_ppp,
            loc_v_dark,
        })
    }

    unsafe fn ensure_capacity(&mut self, gl: &glow::Context, need_w: i32, need_h: i32) {
        if need_w <= self.cap_w && need_h <= self.cap_h {
            return;
        }
        self.cap_w = self.cap_w.max(need_w);
        self.cap_h = self.cap_h.max(need_h);

        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_orig));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            self.cap_w,
            self.cap_h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            None,
        );

        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_h));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            self.cap_w,
            self.cap_h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            None,
        );

        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo_h));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(self.tex_h),
            0,
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo_h);
        gl.delete_texture(self.tex_orig);
        gl.delete_texture(self.tex_h);
        gl.delete_vertex_array(self.vao);
        gl.delete_program(self.prog_h);
        gl.delete_program(self.prog_v);
    }
}

/// Release cached OpenGL shaders and offscreen blur buffers when the app exits.
pub(super) fn destroy_gl_resources(gl: Option<&glow::Context>) {
    let Some(gl) = gl else {
        return;
    };
    if let Ok(mut guard) = slot().lock() {
        if let PipelineSlot::Ready(ref pipe) = *guard {
            unsafe {
                pipe.destroy(gl);
            }
        }
        *guard = PipelineSlot::Uninit;
    }
}

/// Divider placement for a flush edge-to-edge frosted glass bar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GlassDivider {
    Bottom,
    Top,
}

/// Build a Liquid Glass frosted bar/pill `Shape` (GPU dual-pass Gaussian blur over the live
/// framebuffer + specular highlight + hairline divider) for a pre-allocated painter slot.
/// When `rounding <= 0.5`, renders a flush edge-to-edge glass bar with a clean 1px divider on `divider`.
pub(super) fn frosted_glass_bar_shape(
    pill_rect: Rect,
    rounding: f32,
    divider: GlassDivider,
    dark_mode: bool,
) -> egui::Shape {
    if !pill_rect.is_positive() || pill_rect.width() < 4.0 || pill_rect.height() < 4.0 {
        return egui::Shape::Noop;
    }

    let is_rounded = rounding > 0.5;
    let cb = egui_glow::CallbackFn::new(move |info, gl_painter| {
        let gl = gl_painter.gl();
        let screen_w = info.screen_size_px[0] as i32;
        let screen_h = info.screen_size_px[1] as i32;
        if screen_w <= 0 || screen_h <= 0 {
            return;
        }
        let vp = info.viewport_in_pixels();
        if vp.width_px <= 0 || vp.height_px <= 0 {
            return;
        }

        let ppp = info.pixels_per_point.max(1.0);
        let pad = (22.0 * ppp).round() as i32;
        let crop_x0 = (vp.left_px - pad).max(0);
        let crop_y0 = (vp.from_bottom_px - pad).max(0);
        let crop_x1 = (vp.left_px + vp.width_px + pad).min(screen_w);
        let crop_y1 = (vp.from_bottom_px + vp.height_px + pad).min(screen_h);
        let crop_w = crop_x1 - crop_x0;
        let crop_h = crop_y1 - crop_y0;
        if crop_w <= 0 || crop_h <= 0 {
            return;
        }

        let Ok(mut guard) = slot().lock() else {
            return;
        };
        if matches!(*guard, PipelineSlot::Uninit) {
            *guard = match unsafe { GlBlurPipeline::init(gl) } {
                Some(p) => PipelineSlot::Ready(p),
                None => PipelineSlot::Failed,
            };
        }
        let PipelineSlot::Ready(ref mut pipe) = *guard else {
            return;
        };

        let target_fbo = gl_painter.intermediate_fbo();
        let clip_px = info.clip_rect_in_pixels();
        let stride_px = 1.85 * ppp;

        unsafe {
            pipe.ensure_capacity(gl, crop_w, crop_h);
            let cap_w_f = pipe.cap_w as f32;
            let cap_h_f = pipe.cap_h as f32;
            let uv_min_x = 0.5 / cap_w_f;
            let uv_min_y = 0.5 / cap_h_f;
            let uv_max_x = (crop_w as f32 - 0.5).max(0.5) / cap_w_f;
            let uv_max_y = (crop_h as f32 - 0.5).max(0.5) / cap_h_f;

            gl.bind_framebuffer(glow::FRAMEBUFFER, target_fbo);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.tex_orig));
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                crop_x0,
                crop_y0,
                crop_w,
                crop_h,
            );

            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(pipe.fbo_h));
            gl.viewport(0, 0, crop_w, crop_h);
            gl.use_program(Some(pipe.prog_h));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.tex_orig));
            gl.uniform_1_i32(pipe.loc_h_tex.as_ref(), 0);
            gl.uniform_2_f32(pipe.loc_h_step.as_ref(), stride_px / cap_w_f, 0.0);
            gl.uniform_2_f32(
                pipe.loc_h_uv_scale.as_ref(),
                crop_w as f32 / cap_w_f,
                crop_h as f32 / cap_h_f,
            );
            gl.uniform_2_f32(pipe.loc_h_uv_min.as_ref(), uv_min_x, uv_min_y);
            gl.uniform_2_f32(pipe.loc_h_uv_max.as_ref(), uv_max_x, uv_max_y);
            gl.bind_vertex_array(Some(pipe.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            gl.bind_framebuffer(glow::FRAMEBUFFER, target_fbo);
            gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                clip_px.left_px,
                clip_px.from_bottom_px,
                clip_px.width_px,
                clip_px.height_px,
            );
            gl.use_program(Some(pipe.prog_v));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.tex_h));
            gl.uniform_1_i32(pipe.loc_v_blur.as_ref(), 0);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.tex_orig));
            gl.uniform_1_i32(pipe.loc_v_orig.as_ref(), 1);
            gl.uniform_2_f32(pipe.loc_v_step.as_ref(), 0.0, stride_px / cap_h_f);
            gl.uniform_2_f32(pipe.loc_v_uv_min.as_ref(), uv_min_x, uv_min_y);
            gl.uniform_2_f32(pipe.loc_v_uv_max.as_ref(), uv_max_x, uv_max_y);
            gl.uniform_2_f32(
                pipe.loc_v_pill_origin.as_ref(),
                (vp.left_px - crop_x0) as f32,
                (vp.from_bottom_px - crop_y0) as f32,
            );
            gl.uniform_2_f32(
                pipe.loc_v_pill_size.as_ref(),
                vp.width_px as f32,
                vp.height_px as f32,
            );
            gl.uniform_2_f32(pipe.loc_v_tex_size.as_ref(), cap_w_f, cap_h_f);
            gl.uniform_1_f32(pipe.loc_v_radius.as_ref(), if is_rounded { rounding * ppp } else { 0.0 });
            gl.uniform_1_f32(pipe.loc_v_ppp.as_ref(), ppp);
            gl.uniform_1_f32(pipe.loc_v_dark.as_ref(), if dark_mode { 1.0 } else { 0.0 });
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    });

    let cb_shape = egui::Shape::Callback(egui::PaintCallback {
        rect: pill_rect,
        callback: Arc::new(cb),
    });

    let outer_border = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 34)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
    };

    if !is_rounded {
        let y = match divider {
            GlassDivider::Bottom => pill_rect.bottom(),
            GlassDivider::Top => pill_rect.top(),
        };
        let sep = egui::Shape::line_segment(
            [Pos2::new(pill_rect.left(), y), Pos2::new(pill_rect.right(), y)],
            Stroke::new(1.0_f32, outer_border),
        );
        return egui::Shape::Vec(vec![cb_shape, sep]);
    }

    let shadow_alpha = if dark_mode { 72 } else { 18 };
    let shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, if dark_mode { 5.0 } else { 3.0 }),
        blur: if dark_mode { 18.0 } else { 12.0 },
        spread: 0.0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    let shadow_shape = egui::Shape::from(shadow.as_shape(pill_rect, Rounding::same(rounding)));
    let border_shape = egui::Shape::rect_stroke(
        pill_rect,
        Rounding::same(rounding),
        Stroke::new(1.0_f32, outer_border),
    );
    let top_glint = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 44)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 195)
    };
    let inset = rounding.min(pill_rect.width() * 0.25);
    let glint_shape = egui::Shape::line_segment(
        [
            Pos2::new(pill_rect.left() + inset, pill_rect.top() + 1.0),
            Pos2::new(pill_rect.right() - inset, pill_rect.top() + 1.0),
        ],
        Stroke::new(1.0_f32, top_glint),
    );

    egui::Shape::Vec(vec![shadow_shape, cb_shape, border_shape, glint_shape])
}
