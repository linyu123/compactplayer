# macOS-only OpenGL/libmpv diagnostic; writes raw FBO images, not display screenshots.
import ctypes as c
import time
import json
import sys
from pathlib import Path

if len(sys.argv) != 4:
    raise SystemExit("Usage: check-color-gl.py libmpv.dylib video output-prefix")
G = c.CDLL("/System/Library/Frameworks/OpenGL.framework/OpenGL")


def fn(lib, name, rest, args):
    f = getattr(lib, name)
    f.restype = rest
    f.argtypes = args
    return f


vp = c.c_void_p
I = c.c_int
U = c.c_uint
choose = fn(G, "CGLChoosePixelFormat", I, [c.POINTER(U), c.POINTER(vp), c.POINTER(I)])
a = (U * 5)(99, 0x3200, 73, 5, 0)
pf = vp()
n = I()
assert choose(a, c.byref(pf), c.byref(n)) == 0
ctx = vp()
assert (
    fn(G, "CGLCreateContext", I, [vp, vp, c.POINTER(vp)])(pf, None, c.byref(ctx)) == 0
)
assert fn(G, "CGLSetCurrentContext", I, [vp])(ctx) == 0
M = c.CDLL(sys.argv[1])
create = fn(M, "mpv_create", vp, [])
opt = fn(M, "mpv_set_option_string", I, [vp, c.c_char_p, c.c_char_p])
init = fn(M, "mpv_initialize", I, [vp])
cmd = fn(M, "mpv_command", I, [vp, c.POINTER(c.c_char_p)])
get = fn(M, "mpv_get_property_string", vp, [vp, c.c_char_p])
free = fn(M, "mpv_free", None, [vp])
h = create()
for k, v in [
    ("vo", "libmpv"),
    ("hwdec", "videotoolbox"),
    ("pause", "yes"),
    ("ao", "null"),
    ("config", "no"),
    ("target-prim", "bt.709"),
    ("target-trc", "srgb"),
]:
    assert opt(h, k.encode(), v.encode()) >= 0
assert init(h) >= 0


def command(*s):
    r = cmd(h, (c.c_char_p * (len(s) + 1))(*[x.encode() for x in s], None))
    assert r >= 0, (s, r)


def prop(s):
    p = get(h, s.encode())
    v = c.string_at(p).decode() if p else ""
    free(p) if p else None
    return v


class P(c.Structure):
    _fields_ = [("kind", I), ("data", vp)]


CB = c.CFUNCTYPE(vp, vp, c.c_char_p)
D = c.CDLL(None)
dlsym = fn(D, "dlsym", vp, [vp, c.c_char_p])
cb = CB(lambda _, name: dlsym(vp(-2), name))


class Init(c.Structure):
    _fields_ = [("get", CB), ("ctx", vp)]


gi = Init(cb, None)
api = c.create_string_buffer(b"opengl")
rc = vp()
params = (P * 3)(P(1, c.cast(api, vp)), P(2, c.cast(c.byref(gi), vp)), P(0, None))
assert (
    fn(M, "mpv_render_context_create", I, [c.POINTER(vp), vp, c.POINTER(P)])(
        c.byref(rc), h, params
    )
    >= 0
)
tex = U()
fbo = U()
fn(G, "glGenTextures", None, [I, c.POINTER(U)])(1, c.byref(tex))
fn(G, "glBindTexture", None, [U, U])(0xDE1, tex)
fn(G, "glTexImage2D", None, [U, I, I, I, I, I, U, U, vp])(
    0xDE1, 0, 0x8C43, 960, 540, 0, 0x1908, 0x1401, None
)
fn(G, "glGenFramebuffers", None, [I, c.POINTER(U)])(1, c.byref(fbo))
bind = fn(G, "glBindFramebuffer", None, [U, U])
bind(0x8D40, fbo)
fn(G, "glFramebufferTexture2D", None, [U, U, U, U, I])(0x8D40, 0x8CE0, 0xDE1, tex, 0)


class F(c.Structure):
    _fields_ = [("fbo", I), ("w", I), ("h", I), ("fmt", I)]


f = F(fbo.value, 960, 540, 0x8C43)  # SRGB8_ALPHA8, matching GlVideo
zero = I(0)
rp = (P * 4)(
    P(3, c.cast(c.byref(f), vp)),
    P(4, c.cast(c.byref(zero), vp)),
    P(12, c.cast(c.byref(zero), vp)),
    P(0, None),
)
render = fn(M, "mpv_render_context_render", I, [vp, c.POINTER(P)])
command("loadfile", sys.argv[2])
loaded_at = time.monotonic()
while not prop("video-codec"):
    assert time.monotonic() - loaded_at < 10, "video load timeout"
    time.sleep(0.02)
command("seek", "3", "absolute+exact")
for mode in ["auto", "srgb", "experiment", "hdtv", "auto-again"]:
    if mode in ["hdtv", "auto-again"] and "system-gamma" in prop("vf"):
        command("vf", "remove", "@system-gamma")
    command("set", "target-trc", "srgb")
    if mode == "hdtv" and (
        prop("video-params/gamma"),
        prop("video-params/primaries"),
        prop("video-params/colormatrix"),
    ) == ("bt.1886", "bt.709", "bt.709"):
        command("set", "target-trc", "bt.1886")
        shader = Path(__file__).resolve().parent.parent / "resources/hdtv-sdr.glsl"
        command("change-list", "glsl-shaders", "append", str(shader))
    if mode == "auto-again":
        command("set", "glsl-shaders", "")
    if mode == "experiment" and prop("video-params/gamma") == "bt.1886":
        command("vf", "add", "@system-gamma:format=gamma=gamma2.0")
    for _ in range(20):
        assert render(rc, rp) >= 0
        time.sleep(0.02)
    bind(0x8D40, fbo)
    buf = (c.c_ubyte * (960 * 540 * 4))()
    fn(G, "glReadPixels", None, [I, I, I, I, U, U, vp])(
        0, 0, 960, 540, 0x1908, 0x1401, buf
    )
    rgb = bytes(v for i, v in enumerate(buf) if i % 4 != 3)
    open(sys.argv[3] + "-" + mode + ".ppm", "wb").write(b"P6\n960 540\n255\n" + rgb)
    print(
        json.dumps(
            {
                "mode": mode,
                "mean_rgb": sum(rgb) / len(rgb),
                "input": prop("video-params/gamma"),
                "output": prop("video-out-params/gamma"),
                "hw": prop("hwdec-current"),
                "time": prop("time-pos"),
                "primaries": prop("video-params/primaries"),
                "matrix": prop("video-params/colormatrix"),
                "range": prop("video-params/colorlevels"),
                "target_primaries": prop("target-prim"),
                "target_transfer": prop("target-trc"),
            }
        ),
        flush=True,
    )
fn(M, "mpv_render_context_free", None, [vp])(rc)
fn(M, "mpv_terminate_destroy", None, [vp])(h)

fn(G, "CGLSetCurrentContext", I, [vp])(None)
fn(G, "CGLDestroyContext", I, [vp])(ctx)
fn(G, "CGLDestroyPixelFormat", None, [vp])(pf)
