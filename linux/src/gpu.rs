use std::cell::Cell;
use std::ffi::c_void;
use std::mem::MaybeUninit;

use glow::HasContext;
use khronos_egl as egl;
use x11_dl::xlib;

use crate::atlas::{Atlas, ATLAS_COLS};
use crate::rain::HEAD;
use crate::x::{Monitor, X};

const VERTEX: &str = r#"#version 300 es
void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const FRAGMENT: &str = r#"#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D cells;
uniform highp sampler2D atlas;
uniform vec2 cell;
uniform float height;
uniform int atlasCols;
uniform int head;
out vec4 color;
void main() {
    vec2 p = vec2(gl_FragCoord.x, height - gl_FragCoord.y);
    ivec2 size = ivec2(cell);
    ivec2 c = ivec2(p / cell);
    ivec4 s = ivec4(texelFetch(cells, c, 0) * 255.0 + 0.5);
    if (s.g == 0) { color = vec4(0.0, 0.0, 0.0, 1.0); return; }
    ivec2 local = ivec2(p) - c * size;
    if (s.b != 0) local.x = size.x - 1 - local.x;
    vec2 cov = texelFetch(atlas, ivec2(s.r % atlasCols, s.r / atlasCols) * size + local, 0).rg;
    vec3 rgb;
    if (s.g == head) {
        rgb = vec3(0.88, 1.0, 0.92) * cov.r + vec3(0.2, 1.0, 0.4) * cov.g * (1.0 - cov.r);
    } else {
        float t = float(s.g) / float(head - 1);
        float t4 = t * t * t * t;
        rgb = vec3(0.55 * t4, 0.12 + 0.88 * t, 0.22 * t + 0.4 * t4) * cov.r;
    }
    color = vec4(rgb, 1.0);
}
"#;

type Egl = egl::DynamicInstance<egl::EGL1_4>;

struct Window {
    surface: egl::Surface,
    width: u32,
    height: u32,
    cells: glow::Texture,
    allocated: Cell<(usize, usize)>,
}

/// One EGL context drawing every monitor's window from its cell texture and the shared glyph atlas.
pub struct Gpu {
    egl: Egl,
    display: egl::Display,
    context: egl::Context,
    gl: glow::Context,
    program: glow::Program,
    windows: Vec<Window>,
}

impl Gpu {
    /// Opens one window per monitor, as children of `parent` when given, else as override-redirect toplevels.
    pub fn new(x: &X, monitors: &[Monitor], parent: Option<xlib::Window>, atlas: &Atlas) -> Result<Self, String> {
        let egl = unsafe { Egl::load_required_from_filename("libEGL.so.1") }.map_err(|e| format!("libEGL: {e}"))?;
        let display = unsafe { egl.get_display(x.display as egl::NativeDisplayType) }.ok_or("no EGL display")?;
        egl.initialize(display).map_err(|e| format!("eglInitialize: {e}"))?;
        egl.bind_api(egl::OPENGL_ES_API).map_err(|e| format!("eglBindAPI: {e}"))?;
        let attrs = [
            egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8,
            egl::SURFACE_TYPE, egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
            egl::NONE,
        ];
        let config = egl
            .choose_first_config(display, &attrs)
            .map_err(|e| format!("eglChooseConfig: {e}"))?
            .ok_or("no EGL config for GLES 3")?;
        let visual_id = egl.get_config_attrib(display, config, egl::NATIVE_VISUAL_ID).map_err(|e| e.to_string())?;
        let context = egl
            .create_context(display, config, None, &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE])
            .map_err(|e| format!("eglCreateContext: {e}"))?;

        let mut windows = Vec::new();
        for m in monitors {
            let window = unsafe { create_window(x, visual_id as xlib::VisualID, parent, m)? };
            let surface = unsafe { egl.create_window_surface(display, config, window as egl::NativeWindowType, None) }
                .map_err(|e| format!("eglCreateWindowSurface: {e}"))?;
            windows.push((window, surface, m.width, m.height));
        }
        let (_, first, _, _) = windows[0];
        egl.make_current(display, Some(first), Some(first), Some(context)).map_err(|e| e.to_string())?;
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                egl.get_proc_address(name).map_or(std::ptr::null(), |f| f as *const c_void)
            })
        };
        unsafe {
            let program = link(&gl)?;
            gl.use_program(Some(program));
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let atlas_tex = texture(&gl)?;
            gl.tex_image_2d(
                glow::TEXTURE_2D, 0, glow::RG8 as i32, atlas.width as i32, atlas.height as i32, 0,
                glow::RG, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&atlas.pixels)),
            );
            let u = |name| gl.get_uniform_location(program, name);
            gl.uniform_1_i32(u("cells").as_ref(), 0);
            gl.uniform_1_i32(u("atlas").as_ref(), 1);
            gl.uniform_2_f32(u("cell").as_ref(), atlas.cell_w as f32, atlas.cell_h as f32);
            gl.uniform_1_i32(u("atlasCols").as_ref(), ATLAS_COLS as i32);
            gl.uniform_1_i32(u("head").as_ref(), i32::from(HEAD));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(atlas_tex));
            gl.active_texture(glow::TEXTURE0);

            let mut made = Vec::new();
            for (_, surface, width, height) in windows {
                egl.make_current(display, Some(surface), Some(surface), Some(context)).map_err(|e| e.to_string())?;
                // Swaps wait for vblank by default, and four windows each waiting would cap the whole loop.
                egl.swap_interval(display, 0).map_err(|e| e.to_string())?;
                made.push(Window { surface, width, height, cells: texture(&gl)?, allocated: Cell::new((0, 0)) });
            }
            Ok(Gpu { egl, display, context, gl, program, windows: made })
        }
    }

    /// Uploads one monitor's cells (cols x rows) and draws its window.
    pub fn draw(&self, screen: usize, cells: &[[u8; 4]], cols: usize, rows: usize) -> Result<(), String> {
        let w = &self.windows[screen];
        let (egl, gl) = (&self.egl, &self.gl);
        egl.make_current(self.display, Some(w.surface), Some(w.surface), Some(self.context)).map_err(|e| e.to_string())?;
        unsafe {
            gl.viewport(0, 0, w.width as i32, w.height as i32);
            gl.uniform_1_f32(gl.get_uniform_location(self.program, "height").as_ref(), w.height as f32);
            gl.bind_texture(glow::TEXTURE_2D, Some(w.cells));
            if w.allocated.get() != (cols, rows) {
                gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, cols as i32, rows as i32);
                w.allocated.set((cols, rows));
            }
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D, 0, 0, 0, cols as i32, rows as i32,
                glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(cells.as_flattened())),
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        egl.swap_buffers(self.display, w.surface).map_err(|e| format!("eglSwapBuffers: {e}"))
    }

}

impl Drop for Gpu {
    fn drop(&mut self) {
        let _ = self.egl.make_current(self.display, None, None, None);
        for w in &self.windows {
            let _ = self.egl.destroy_surface(self.display, w.surface);
        }
        let _ = self.egl.destroy_context(self.display, self.context);
        let _ = self.egl.terminate(self.display);
    }
}

unsafe fn texture(gl: &glow::Context) -> Result<glow::Texture, String> {
    let tex = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    for (param, value) in [
        (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
        (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameter_i32(glow::TEXTURE_2D, param, value as i32);
    }
    Ok(tex)
}

unsafe fn link(gl: &glow::Context) -> Result<glow::Program, String> {
    let program = gl.create_program()?;
    for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(format!("shader: {}", gl.get_shader_info_log(shader)));
        }
        gl.attach_shader(program, shader);
    }
    gl.link_program(program);
    if !gl.get_program_link_status(program) {
        return Err(format!("link: {}", gl.get_program_info_log(program)));
    }
    Ok(program)
}

unsafe fn create_window(
    x: &X,
    visual_id: xlib::VisualID,
    parent: Option<xlib::Window>,
    m: &Monitor,
) -> Result<xlib::Window, String> {
    let xl = &x.xlib;
    let mut template: xlib::XVisualInfo = MaybeUninit::zeroed().assume_init();
    template.visualid = visual_id;
    let mut count = 0;
    let info = (xl.XGetVisualInfo)(x.display, xlib::VisualIDMask, &mut template, &mut count);
    if info.is_null() || count == 0 {
        return Err(format!("no X visual {visual_id:#x}"));
    }
    let (visual, depth) = ((*info).visual, (*info).depth);
    (xl.XFree)(info.cast());

    let empty = [0i8; 8];
    let bitmap = (xl.XCreateBitmapFromData)(x.display, x.root, empty.as_ptr(), 1, 1);
    let mut black: xlib::XColor = MaybeUninit::zeroed().assume_init();
    let cursor = (xl.XCreatePixmapCursor)(x.display, bitmap, bitmap, &mut black, &mut black, 0, 0);
    (xl.XFreePixmap)(x.display, bitmap);

    let mut attrs: xlib::XSetWindowAttributes = MaybeUninit::zeroed().assume_init();
    attrs.colormap = (xl.XCreateColormap)(x.display, x.root, visual, xlib::AllocNone);
    attrs.background_pixel = 0;
    attrs.border_pixel = 0;
    attrs.override_redirect = xlib::True;
    attrs.cursor = cursor;
    let mask = xlib::CWColormap | xlib::CWBackPixel | xlib::CWBorderPixel | xlib::CWOverrideRedirect | xlib::CWCursor;
    let window = (xl.XCreateWindow)(
        x.display,
        parent.unwrap_or(x.root),
        m.x,
        m.y,
        m.width,
        m.height,
        0,
        depth,
        xlib::InputOutput as u32,
        visual,
        mask,
        &mut attrs,
    );
    (xl.XMapRaised)(x.display, window);
    Ok(window)
}
