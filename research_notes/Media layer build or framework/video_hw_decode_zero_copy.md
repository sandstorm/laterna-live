# Hardware video decoding with zero-copy delivery into GL ES textures (Rust, macOS ANGLE/Metal + Linux EGL)

Researched 2026-12-19 using about 20 web searches and fetches of single files. Nothing was cloned. Many of the sources are from 2015–2023 and are marked as such.

## FFmpeg hwaccel from Rust (VideoToolbox on macOS; VAAPI / NVDEC on Linux)

### Takeaway
The FFmpeg hwaccel pattern works from Rust. You set `hw_device_ctx`, add a `get_format` callback, and receive `AV_PIX_FMT_VIDEOTOOLBOX` or `AV_PIX_FMT_VAAPI` frames. ffmpeg-next does not wrap these calls, so the code goes through `ffmpeg::ffi` (ffmpeg-sys-next), roughly 100–200 lines of unsafe code. Existing crates (video-rs, mediadecode-ffmpeg, rsmpeg) can serve as templates. For zero-copy you then read the native handle out of `frame->data[3]` and skip `av_hwframe_transfer_data`. That handle is a CVPixelBufferRef on macOS (giving an IOSurface) and a VASurfaceID on Linux (exported to a dmabuf, then imported as an EGLImage).

### Cited Findings
- video-rs 0.8.1 (built on ffmpeg-next) sets up hwaccel in a `HardwareAccelerationContext`. It finds the codec's hw pixel format, sets `get_format`, then creates and attaches the `hw_device_ctx`. The low-level calls live in its own `ffi_hwaccel` module (`codec_context_hwaccel_set_get_format`, `codec_context_hwaccel_set_hw_device_ctx`), not in ffmpeg-next. Device types include VaApi, Cuda, VideoToolbox, Drm, Vulkan and others; D3D12Va is `unimplemented!()` — [video-rs hwaccel.rs](https://docs.rs/crate/video-rs/0.8.1/source/src/hwaccel.rs)
- mediadecode-ffmpeg 0.3.0 has a raw `extern "C" get_hw_format` callback that walks the codec's hw config table for HW_DEVICE_CTX methods. lumen-engine-ffmpeg uses the same pattern with Metal and Vulkan backends. rsmpeg (tracking FFmpeg 8.0) has safe wrappers in `avutil/hwcontext.rs` — [mediadecode-ffmpeg ffi.rs](https://docs.rs/crate/mediadecode-ffmpeg/0.3.0/source/src/ffi.rs); [lumen-engine-ffmpeg video.rs](https://docs.rs/lumen-engine-ffmpeg/0.2.0/src/lumen_ffmpeg/video.rs.html); [rsmpeg hwcontext.rs](https://docs.rs/crate/rsmpeg/latest/source/src/avutil/hwcontext.rs)
- FFmpeg's C reference for the callback and device setup is `vaapi_transcode.c` / `hw_decode.c` — [FFmpeg vaapi_transcode example](https://ffmpeg.org/doxygen/4.4/vaapi_transcode_8c-example.html)
- A minimal VAAPI → EGL zero-copy example, described as essentially how mpv and Kodi do the interop: after `avcodec_receive_frame`, take the `VASurfaceID` from `frame->data[3]`, then call `vaExportSurfaceHandle(VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2, READ_ONLY | SEPARATE_LAYERS)`, then `vaSyncSurface`. Each plane becomes an EGLImage via `eglCreateImageKHR(EGL_LINUX_DMA_BUF_EXT)` with `DRM_FORMAT_R8` (Y) and `DRM_FORMAT_GR88` (UV, half size), then `glEGLImageTargetTexture2DOES`. A shader does YUV→RGB with two ordinary `sampler2D`s, no `samplerExternalOES`. The surface can be larger than the video, so texcoords must be scaled. Only NV12 is handled, and no DRM format modifiers are passed. The GLX path crashes in Mesa, and EGL is the one that works — [kajott VAAPI-EGL gist](https://gist.github.com/kajott/d1b29c613be30893c855621edd1f212e)
- Mozilla's Wayland VA-API work maps dmabuf fds into EGLImages without a copy. It warns that VA surfaces and GEM objects do not map one to one, so the buffer under an fd can change — [Mozilla bug 1616185](https://bugzilla.mozilla.org/show_bug.cgi?id=1616185)
- mpv's VAAPI→dmabuf export works on Intel/Wayland. A similar approach failed on an AMD GPU at the time — [Mozilla bug 1610199](https://bugzilla.mozilla.org/show_bug.cgi?id=1610199)
- A Mozilla commenter said zero-copy VA-API over dmabuf "doesn't always make a significant difference" (older, 2020) — [Mozilla bug 1629788](https://bugzilla.mozilla.org/show_bug.cgi?id=1629788)
- NVIDIA: mpv uses NVDEC directly (CUDA interop), and users describe that interop as copying the NVDEC frame into a GL/Vulkan texture, so it is not zero-copy. nvidia-vaapi-driver (community) provides VA-API on NVDEC, mainly for Firefox, and needs EGL. In 2022 a Mozilla bug said the proprietary driver did not support dmabuf. A later bug, "[NVIDIA] VA-API dmabuf surface copy doesn't work", was fixed for Firefox 111. A 2025 NVIDIA forum post says EGLStream on X11 has no zero-copy decoder→compositor sharing — [nvidia-vaapi-driver](https://github.com/pop-os/nvidia-vaapi-driver); [NVIDIA forum 2025](https://forums.developer.nvidia.com/t/support-for-dma-buf-zero-copy-compositing-under-x11-eglstream-for-firefox-webrender-compositor/340415); [Mozilla bug 1777392](https://bugzilla.mozilla.org/show_bug.cgi?id=1777392)
- mpv with `--hwdec=vaapi` on Vulkan once failed with "unsupported VA image format nv12". The fix pointed to `VK_EXT_image_drm_format_modifier`, which shows that modifiers matter on some drivers — [libplacebo issue 147](https://code.videolan.org/videolan/libplacebo/-/issues/147)
- `av_hwframe_map` VAAPI → DRM_PRIME gives NV12 (YUV), not RGB. Colour conversion stays with the consumer — [libav-user 2019](https://ffmpeg.org/pipermail/libav-user/2019-July/011887.html)
- FFmpeg has a VideoToolbox ProRes hwaccel (`prores_videotoolbox`, pixfmt `AV_PIX_FMT_VIDEOTOOLBOX`), added November 2021 by rcombs. VideoToolbox alpha support landed in the same series and maps `kCVPixelFormatType_4444AYpCbCr16` to `AV_PIX_FMT_AYUV64`. A ProRes RAW VT hwaccel was proposed in August 2025 (PR #20298) — [cvslog proresdec VT](https://ffmpeg.org/pipermail/ffmpeg-cvslog/2021-November/129885.html); [cvslog VT alpha](https://ffmpeg.org/pipermail/ffmpeg-cvslog/2021-November/129883.html); [ffmpeg-devel 2025-08](https://ffmpeg.org/pipermail/ffmpeg-devel/2025-August/347884.html)
- Field reports: ticket #9546 (2021) says prores/vp9 VT "not working". Ticket #10182 was closed "works for me" once a pixel format such as uyvy422/p210le was given — [trac #9546](https://trac.ffmpeg.org/ticket/9546); [trac #10182](https://trac.ffmpeg.org/ticket/10182)

### Inferences
- Laterna already links ffmpeg-next, so the lowest-risk step is hwaccel inside the current decoder thread. On macOS: VT device ctx, then take the CVPixelBuffer from `data[3]` and hand its IOSurface to the GL thread (see the ANGLE section). On Linux/Intel+AMD: VAAPI, `vaExportSurfaceHandle`, then dmabuf → EGLImage per plane (R8 + GR88), with YUV→RGB in a small shader. sws_scale and the RGBA upload both go away.
- The GL thread would need EGL extension entry points that Laterna does not load yet (`eglCreateImageKHR`, `glEGLImageTargetTexture2DOES` on Linux; `eglCreatePbufferFromClientBuffer`/`eglBindTexImage` on ANGLE). Laterna loads GL via dlopen, so these are a few more `eglGetProcAddress` lookups.
- NVIDIA on Linux has no reliable zero-copy GL path. Options are a copy (NVDEC → CUDA → GL interop, or transfer to system memory) or nvidia-vaapi-driver with its caveats.
- Lifetime: the decoder's surface pool recycles surfaces. The AVFrame (or the CVPixelBuffer/VA surface) must be held until the GPU has finished sampling, using a fence or a hold of one frame or more. This is the same rule as the IOSurface-recycling warning in Apple's WWDC talk, below.

### Gaps
- No current (2026) statement of the ffmpeg-next API surface for hwaccel was found. The checked crates all drop to ffi.
- No numbers found on CPU or latency savings for VAAPI zero-copy against download + upload at 1080p/4K.
- NVIDIA's current driver state (2026) for EGL dmabuf import of NVDEC output is unclear. The sources conflict and are dated 2022–2025.

## ANGLE Metal backend: EGL_ANGLE_iosurface_client_buffer, and AVFoundation from Rust

### Takeaway
ANGLE's Metal backend wraps an IOSurface plane directly as an MTLTexture (`newTextureWithDescriptor:iosurface:plane:`), so binding to a GL texture copies nothing. It accepts only R8, R16, RG8, RG16, RGBA8, BGRA8, RGB(X)8, RGBA16F and RGB10A2 per plane. NV12/P010 work plane by plane (Y as R8/R16, UV as RG8/RG16) with YUV→RGB in a shader. ProRes 4444's native `y416` (16-bit AYCbCr, one interleaved plane) is not in the list. For ProRes alpha you have to ask VideoToolbox for BGRA (`32BGRA`) or `64RGBAHalf` and pay for its internal conversion, which runs on the GPU or media engine (VTPixelTransferSession), not on the CPU. Interleaved 4:2:2 formats (2vuy/yuvs) are not supported either.

### Cited Findings
- Extension spec format table: GL_RED (UNSIGNED_BYTE / UNSIGNED_SHORT), GL_R16UI, GL_RG (UB/US), GL_RGB, GL_RGBA, GL_BGRA_EXT, GL_RGB10_A2 (UNSIGNED_INT_2_10_10_10_REV), GL_RGBA + GL_HALF_FLOAT. Any other combination gives EGL_BAD_PARAMETER. Plane is chosen by `EGL_IOSURFACE_PLANE_ANGLE`. `EGL_TEXTURE_TARGET` must match `EGL_BIND_TO_TEXTURE_TARGET_ANGLE` from the config: RECTANGLE on macOS/CGL, 2D on iOS. Version 6 added R16/RG16 for P010. The surface's contents are undefined while it is bound. The spec is still "Draft" — [ANGLE EGL_ANGLE_iosurface_client_buffer.txt](https://chromium.googlesource.com/angle/angle/+/HEAD/extensions/EGL_ANGLE_iosurface_client_buffer.txt)
- ANGLE Metal implementation (`IOSurfaceSurfaceMtl.mm`): the format table is the same (R8, R16, RG8, RG16, RGB→BGRX/RGBX only for 'BGRA'/'RGBA' surfaces, RGBA8, BGRA8, RGBA16F, BGR10A2). It creates a 2D, non-mipmapped MTLTexture with `newTextureWithDescriptor:iosurface:plane:`, which makes no copy. Plane width and height are checked against `IOSurfaceGetWidthOfPlane/HeightOfPlane`. A FIXME notes the format is not checked against the plane. The IOSurface is CFRetain'd. `bindTexImage` marks the resource written so that CPU readback waits. There are no IOSurfaceLock calls. For GL_RGB, alpha=1 is written into the shared surface on the GPU — [ANGLE IOSurfaceSurfaceMtl.mm](https://chromium.googlesource.com/angle/angle/+/HEAD/src/libANGLE/renderer/metal/IOSurfaceSurfaceMtl.mm)
- Chromium binds NV12 IOSurfaces plane by plane: one pbuffer per plane, Y as GL_RED, UV at half width/height as GL_RG, then a YUV→RGB converter. Newer Chromium (`egl_surface_io_surface.cc`) queries the target via `EGL_BIND_TO_TEXTURE_TARGET_ANGLE` and rejects a bind whose target does not match — [Chromium gl_image_io_surface_egl.mm (v77)](https://chromium.googlesource.com/chromium/src/+/refs/tags/77.0.3812.0/ui/gl/gl_image_io_surface_egl.mm); [Chromium egl_surface_io_surface.cc](https://chromium.googlesource.com/chromium/src/+/HEAD/ui/gl/egl_surface_io_surface.cc)
- Firefox (bug 2048254, fixed in Firefox 154, 2026) added `EGL_ANGLE_iosurface_client_buffer` binding as part of moving WebGL to ANGLE's Metal backend on macOS. `MacIOSurface::BindTexImage` creates a pbuffer, binds it and destroys the pbuffer right away, since the binding stays valid. The target is GL_TEXTURE_RECTANGLE on CGL and is queried on EGL, and 2D versus RECTANGLE changes whether texcoords are normalized. The extension does not support Apple's interleaved 4:2:2 formats, so Firefox moved to biplanar 8-bit 4:2:2 (bug 2048665). Further WebRender fixes are tracked in bug 2052522 — [Mozilla bug 2048254](https://bugzilla.mozilla.org/show_bug.cgi?id=2048254)
- Apple WWDC20 "Decode ProRes with AVFoundation and VideoToolbox": the native outputs are ProRes 4444 → `y416` (`kCVPixelFormatType_4444AYpCbCr16`), ProRes 422 → `v216`, ProRes RAW → `RGhA` (RGBA half). Asking for another format makes AVAssetReader/VT convert through an automatic VTPixelTransferSession ("avoiding these buffer copies will improve your application efficiency immensely"). Hardware decode is on by default. `RequireHardwareAcceleratedVideoDecoder` forces it. Decoders run out of process. Use `kVTDecodeFrame_EnableAsynchronousDecompression`. Do not block in the output callback, because that causes back-pressure. `alwaysCopiesSampleData = NO`. Call `VTRegisterProfessionalVideoWorkflowVideoDecoders` once. CVPixelBuffers are IOSurface-backed and recycled by the pool, so the consumer must hold them (IOSurfaceIncrementUseCount, or CVMetalTextureCache) until the GPU is done — [WWDC20 session 10090](https://developer.apple.com/videos/play/wwdc2020/10090/)
- `kCVPixelFormatType_4444AYpCbCr16`: 16-bit little-endian A, Y', Cb, Cr; full-range alpha, video-range YCbCr — [Apple CoreVideo pixel format identifiers](https://developer.apple.com/documentation/corevideo/pixel-format-identifiers.md)
- Rust bindings: `objc2-av-foundation` (part of objc2; generated bindings incl. AVAssetReader, AVAssetReaderTrackOutput). A separate `avplayer` crate wraps AVPlayer/AVAssetReader for reading frame by frame — [objc2-av-foundation docs](https://docs.rs/objc2-av-foundation/0.3.2); [avplayer crate](https://docs.rs/crate/avplayer/0.1.0/source/Cargo.toml)

### Inferences
- Per format on ANGLE/Metal:
  - H.264/HEVC 8-bit: VT gives NV12 (`420v`/`420f`). Bind plane 0 as R8 and plane 1 as RG8, then YUV→RGB in the shader. No copy.
  - HEVC 10-bit: P010 (`x420`), bound as R16 + RG16.
  - ProRes 4444 + alpha: the native `y416` cannot be bound. Ask VT for `kCVPixelFormatType_32BGRA` (8-bit, bound as GL_BGRA_EXT) or `64RGBAHalf` (bound as GL_RGBA/HALF_FLOAT). VT converts on Apple's hardware path, which is far cheaper than the current sws_scale on the CPU, and the result is a single texture with straight (non-premultiplied) alpha.
  - Possible later trick: ask for a biplanar 4:4:4 format plus a separate alpha. No such Apple pixel format was found, so this is unverified.
- Texture target on ANGLE Metal: query `EGL_BIND_TO_TEXTURE_TARGET_ANGLE`. The Metal implementation creates 2D textures, and Firefox and Chromium both handle either target. If it reports RECTANGLE, the cables shaders that sample `sampler2D` would need a blit pass or the ANGLE_texture_rectangle path. Check this in Laterna's ANGLE build before designing around it.
- Binding: one pbuffer per IOSurface plane, then `eglBindTexImage` to a GL texture. Following Firefox, the pbuffer can be destroyed right after binding. Creating pbuffers each frame costs something. The usual fix (Chromium, CVMetalTextureCache) is to cache by IOSurface ID, since the VT pool recycles a small set of surfaces.
- FFmpeg-VT and AVFoundation both end in the same CVPixelBuffer→IOSurface handoff. FFmpeg-VT keeps one demux/decode code path across platforms (seeking, looping and audio all stay in ffmpeg). AVAssetReader is Apple's ProRes-tuned path but adds an objc2 layer for macOS only.

### Gaps
- Not verified: which target (2D or RECTANGLE) Laterna's pinned ANGLE build reports for `EGL_BIND_TO_TEXTURE_TARGET_ANGLE` with the Metal backend. The Metal code creates 2D textures, but the config attribute was not read.
- No benchmark found for the cost of VT's internal y416→BGRA conversion.
- No public statement found on how WebKit's own ANGLE-based WebGL handles video IOSurfaces today, beyond the 2019 bug that says the iosurface extension is enough.

## GStreamer (decodebin / vtdec / vah264dec / nvh264dec + gst-gl + appsink) with an external EGL/ANGLE context

### Takeaway
On Linux, GStreamer can share textures with an app's EGL context: wrap the app context with `gst_gl_context_new_wrapped`, then GLMemory reaches an appsink, and VA/dmabuf → glupload works. The setup is known to be fiddly (activate the wrapped context and call `fill_info`). On macOS gst-gl targets CGL/Cocoa, and I found no evidence that gst-gl runs on ANGLE's EGL. With ANGLE fixed, GStreamer on the Mac would have to hand over CVPixelBuffers or system memory, not GLMemory. Seamless loops need segment seeks, not EOS restarts or about-to-finish.

### Cited Findings
- A wrapped context lets GStreamer create its own context that shares with the app's. The usual EGL pattern is `GstGLDisplayEGL` from the app's EGLDisplay, then `gst_gl_context_new_wrapped(display, ctx, GST_GL_PLATFORM_EGL, GST_GL_API_GLES2)`. A recurring failure is that the wrapped context cannot get its config until `gst_gl_context_activate` + `gst_gl_context_fill_info` are called — [gstreamer-devel 2021-08](https://lists.freedesktop.org/archives/gstreamer-devel/2021-August/078662.html); [GStreamer discourse: shared context failing to fill info](https://discourse.gstreamer.org/t/shared-context-failing-to-fill-info/5568); [discourse: wrapped context check_feature](https://discourse.gstreamer.org/t/wrapped-gl-context-gst-gl-context-check-feature-does-not-delegate-to-gst-gl-context-egl-check-feature/5604)
- WebKit's GStreamer GL video sink (Linux ports) uses glupload + glcolorconvert into an appsink, with a small buffer count, and activates and fills the wrapped context with WebKit's shared context — [WebKit GLVideoSinkGStreamer.cpp](https://opensource.apple.com/source/WebCore/WebCore-7609.3.5.0.2/platform/graphics/gstreamer/GLVideoSinkGStreamer.cpp.auto.html)
- macOS gst-gl history: CGL/Cocoa support (Meson detection added in 2018). EGL+X11+swrast on OS X existed only as a 2015 side path. A 2018 issue says uploading textures to an app failed on macOS (servo/media) — [GNOME bug 796904](https://bugzilla.gnome.org/show_bug.cgi?id=796904); [gst-plugins-base issue 671](https://gitlab.freedesktop.org/gstreamer/gst-plugins-base/issues/671); [GNOME bug 752743](https://bugzilla.gnome.org/show_bug.cgi?id=752743)
- glupload's DMABuf caps feature is limited to EGL builds (Linux) — [search result: gstglupload.c](https://coral.googlesource.com/imx-gst-plugins-bad/+/refs/heads/alpha/gst-libs/gst/gl/gstglupload.c)
- Seeking design: a FLUSH|SEGMENT seek starts a seamless loop, and non-flush SEGMENT seeks on SEGMENT_DONE continue it. Non-segment seeks emit EOS at the end — [GStreamer seeking design](https://gstreamer.freedesktop.org/documentation/design/seeking.html); [segment-loop gist](https://gist.github.com/DavidVentura/ab192917b834ab3abd4b260651a70d4f)
- about-to-finish/playbin gapless looping has a record of stalls. One report has a hang of more than 1 s at the replay transition, and playbin3 freezes on very short loops (2010–2017 era) — [GNOME bug 686153](https://bugzilla.gnome.org/show_bug.cgi?id=686153); [gst-plugins-base issue 657](https://gitlab.freedesktop.org/gstreamer/gst-plugins-base/issues/657); [libcinder looping stutter](https://discourse.libcinder.org/t/gstplayer-looping-stutter/1479)
- GStreamer's v4l2 stateless VP9 alpha uses a codec-alpha wrapper bin that splits off the alpha stream and decodes it separately — [GStreamer v4l2slvp9alphadecodebin](https://gstreamer.freedesktop.org/documentation/v4l2codecs/v4l2slvp9alphadecodebin.html)

### Inferences
- Under the "GL ES via ANGLE on Mac is fixed" constraint, GStreamer's GL integration helps only on Linux. On macOS you would still write the IOSurface→ANGLE binding yourself, which is the part FFmpeg-VT also needs. GStreamer would then add a large runtime dependency (plugins, a GLib main loop, packaging on macOS) without saving the platform-specific GL work.
- Frame-accurate seeking (ACCURATE) and segment looping exist, but you hand clocking over to GStreamer's pipeline clock. A switcher that drives media time from its own show clock (timeline time) would have to fight that or run pipelines with sync=false and pull frames itself.

### Gaps
- No source found, current or old, of gst-gl running on ANGLE (EGL on Metal) on macOS.
- No GStreamer latency numbers found for decode-ahead or ACCURATE seeks on 1080p ProRes/H.264.
- Not reviewed: the gstreamer-rs `gstreamer-gl` examples (glupload into an external context), which ran out of tool budget.

## libmpv render API (mpv_render_context, OpenGL)

### Takeaway
libmpv's render API draws into an FBO on the app's GL context. It is built for one player per view, with its own clock and A/V sync. It does not give you decoded textures in a shared format. Running 4–8 instances means 4–8 mpv cores, each with its own render context, and frame-exact control from an outside timeline is awkward. It is a poor fit for clips used as textures in patches. Alpha output through the render API was not documented in what I found.

### Cited Findings
- The render API calls back through `mpv_render_context_set_update_callback` when a new frame is ready. Rendering should run on a separate thread from normal libmpv use. The GL context must be current and must be the same one the render context was created with — [libmpv render.h (radiance-libmpv-sys copy)](https://docs.rs/crate/radiance-libmpv-sys/3.1.0/source/include/render.h); [libmpv render.h doxygen](https://ccoderun.ca/programming/doxygen/mpv/render_8h.html)
- `mpv_render_frame_info` flags (PRESENT, REDRAW, REPEAT, BLOCK_VSYNC) describe the next frame. Before API 1.105 (mpv 0.29), `MPV_RENDER_PARAM_ADVANCED_CONTROL` could deadlock — [libmpv render.h](https://git.tjdev.de/mirror/mpv/src/branch/absurd_test3/libmpv/render.h)
- Rust bindings exist (libmpv2 crate) — [libmpv2 render.rs](https://docs.rs/libmpv2/5.0.1/src/libmpv2/mpv/render.rs.html)

### Inferences
- mpv's value is display-quality scaling and colour, hwdec interop and A/V sync, none of which Laterna needs for clips as textures. mpv renders into an FBO, meaning one GPU pass per frame into an RGBA texture. That is not zero-copy in the strict sense but is fully on the GPU, and its hwdec interop would handle VT/VAAPI. Each instance has its own core and thread pool, and frame-exact sync to the show clock needs `seek ... exact` or frame stepping, which mpv does not frame-lock.

### Gaps
- No evidence found on libmpv with ANGLE/EGL on macOS (mpv's macOS backends are CGL/Cocoa, Vulkan through MoltenVK, or the newer libmpv Metal-free paths; unverified).
- No data on alpha output via render API, or on how many instances run at once.

## ProRes 4444 alpha and VP9 alpha: hardware support and how alpha arrives

### Takeaway
ProRes is decoded in hardware only on Apple. M1 Pro/Max and later have dedicated ProRes engines (Max/Ultra-class chips have two). The output is `y416` (16-bit AYCbCr 4:4:4:4) natively, or BGRA/RGBAHalf after VT's own conversion. On Linux ProRes is always FFmpeg software decode (`yuva444p10le/12le`). VP9 alpha is not decoded in hardware on any of the target platforms (NVDEC states no alpha). The alpha is a second VP9 stream in Matroska BlockAdditional, which FFmpeg decodes only with libvpx (a second decoder instance, giving YUVA420P). The common hardware workaround is to decode the colour and alpha streams with two decoders.

### Cited Findings
- M1 Pro has a dedicated ProRes engine and plays several 4K/8K ProRes streams at once. M1 Max has two ProRes accelerators — [Apple newsroom M1 Pro/Max](https://www.apple.com/newsroom/2021/10/introducing-m1-pro-and-m1-max-the-most-powerful-chips-apple-has-ever-built/)
- M4 Max spec: two ProRes encode/decode engines (Apple Community thread quoting the spec). The thread got no answer on whether two engines mean two streams in parallel — [Apple Community thread](https://discussions-jp-prz.apple.com/thread/256019771)
- The ProRes 4444 native decode format is `y416` (WWDC20). FFmpeg maps it to `AV_PIX_FMT_AYUV64` — [WWDC20 10090](https://developer.apple.com/videos/play/wwdc2020/10090/); [FFmpeg VT alpha commit](https://ffmpeg.org/pipermail/ffmpeg-cvslog/2021-November/129883.html)
- One forum report (single user, M1 Max) of transparent ProRes 4444 showing black. It may concern export, not decode — [Apple dev forum 694622](https://developer.apple.com/forums/thread/694622)
- NVDEC does not decode alpha (NVIDIA staff replies) — [NVIDIA forum alpha VP9](https://forums.developer.nvidia.com/t/can-i-use-nvdecoder-to-decode-the-video-with-alpha-channel-and-get-rgba-images/109468); [NVIDIA forum HEVC alpha](https://forums.developer.nvidia.com/t/does-video-codec-sdk-12-1-support-decoding-alpha-channel-in-hevc/279891)
- FFmpeg's libvpx wrapper decodes the BlockAdditional (`additional_id == 1`) alpha stream with a second libvpx instance and outputs YUVA420P — [FFmpeg libvpxdec.c](https://fuchsia.googlesource.com/third_party/ffmpeg/+/n4.0.1/libavcodec/libvpxdec.c)
- VLC handles VP9 alpha as a separate VP9 stream. A draft MR adds d3d11va hardware decode for VP9 alpha (Windows only) — [VLC MR 3601](https://code.videolan.org/videolan/vlc/-/merge_requests/3601)
- Intel QSV/VAAPI have no encode or decode with alpha (Intel community thread) — [Intel community](https://community.intel.com/t5/Media-Intel-oneAPI-Video/VAAPI-QSV-encode-video-with-alpha-channel/m-p/1305071)
- FFmpeg trac #9546 (2021): vp9_videotoolbox reported as not available — [trac #9546](https://trac.ffmpeg.org/ticket/9546)

### Inferences
- For Laterna:
  - ProRes 4444 on Mac: VT hardware, output as BGRA or RGBAHalf IOSurface, then ANGLE binding. No CPU decode, no CPU copy.
  - ProRes 4444 on Linux: stays software. This is the current path, perhaps with sws to RGBA replaced by a YUVA upload plus shader conversion to cut CPU cost.
  - VP9 alpha: stays software everywhere (libvpx). It could become two hardware decodes (colour + alpha as separate VP9 streams) on VAAPI or VT (VT VP9 support varies by OS and chip), but this is a project of its own.
  - For alpha clips in hardware on Apple, HEVC with alpha (VT supports it on recent macOS) could be the format to recommend instead of VP9 alpha. Not verified in this research.

### Gaps
- No public per-chip count of how many ProRes 4444 1080p/4K streams decode at once.
- HEVC-with-alpha decode support in VT and its output pixel format were not checked.
- Not checked: VP9 hardware decode on Apple Silicon via VT for third-party apps in 2026.

## Several videos at once (4–8 × 1080p): session limits, memory, CPU

### Takeaway
I found no authoritative per-platform limits on hardware decoder sessions. Apple says M1 Pro and later handle "several 4K/8K ProRes streams" at once. Consumer NVIDIA cards historically limit encode sessions, not decode. Memory per 1080p NV12 surface is about 3 MB (1920×1080×1.5), and decoders keep pools of about 10–20 surfaces per stream (my estimate). For 4–8 streams this is small next to the RGBA staging that software decode needs.

### Cited Findings
- M1 Pro: several 4K/8K ProRes streams at once; M1 Max: two ProRes accelerators — [Apple newsroom](https://www.apple.com/newsroom/2021/10/introducing-m1-pro-and-m1-max-the-most-powerful-chips-apple-has-ever-built/)
- VT decode runs out of process. Its output is serialized per session, and blocking the output callback back-pressures the decoder — [WWDC20 10090](https://developer.apple.com/videos/play/wwdc2020/10090/)

### Inferences
- Each software 1080p RGBA frame is 8.3 MB (4K: 33 MB). With 8 clips at 60 fps, upload alone is about 4 GB/s (1080p) of CPU→GPU traffic plus sws_scale CPU time. Zero-copy hardware decode removes both. This is the main gain with many clips, more than the latency.
- Surface pool sizes must account for frames the GL side holds. If decode-ahead plus GL holds exceed the pool, the decoder stalls. In FFmpeg, `extra_hw_frames` on the codec context raises the pool.

### Gaps
- No benchmark found with CPU percentages for N simultaneous hardware decodes (VT or VAAPI) against software. Laterna would have to measure (`mise run bench` style) on the owner's machines.
- Hardware decoder session limits (Intel/AMD VAAPI, Apple VT) are not documented in what I found.

## Latency and upload cost: glTexImage2D vs PBO vs zero-copy

### Takeaway
Upload numbers in public are old and depend on the hardware. A 1080p RGBA glTexSubImage2D takes about 1.7–3.5 ms on 2012-era desktop GPUs, PBO can halve that or not help at all, the first upload into a new texture can cost about 14 ms, and 4K is about 4× more. Zero-copy removes the upload and the CPU colour conversion entirely. The added cost is a YUV→RGB shader pass, small on the GPU. Decode latency itself is unchanged or better with hardware. The latency that matters is decode-ahead depth, which Laterna sets.

### Cited Findings
- Khronos forum benchmark (frame size per that thread): GTX 285 glTexSubImage2D 3.55 ms against PBO total 1.74 ms (memcpy 1.67 ms). Quadro 600 plain 2.63 ms against PBO 3.35 ms — [Khronos: First glTexSubImage2D slow / PBO thread](https://community.khronos.org/t/first-gltexsubimage2d-on-a-new-texture-is-slow/107239)
- The first glTexSubImage2D on a new texture took about 14 ms, later calls about 0.03 ms (driver allocation is deferred), so reuse textures with glTexSubImage2D instead of calling glTexImage2D every frame — [Khronos thread](https://community.khronos.org/t/first-gltexsubimage2d-on-a-new-texture-is-slow/107239)
- PBO about 15–20% faster than glTexSubImage2D for RGBA on PowerVR — [Imagination forum](https://forums.imgtec.com/t/understanding-pbo-texture-uploads/2358)
- A gamedev thread on 4K video: a 1080p RGBA memcpy into mapped memory took 5+ ms. For 4K, upload YUV planes instead of RGBA — [gamedev.net fastest way to stream video](https://www.gamedev.net/forums/topic/641283-fastest-way-to-stream-video-to-texture/5049834/)
- NVIDIA GTC 2012 "Texture Transfers" covers copy-engine overlap with PBOs and multiple contexts (numbers not pulled) — [NVIDIA GTC2012 S0356](https://developer.download.nvidia.com/GTC/PDF/GTC2012/PresentationPDF/S0356-GTC2012-Texture-Transfers.pdf)
- Chromium keeps a texture upload perftest (`gpu/perftests/texture_upload_perftest.cc`) — [Chromium perftest](https://sources.debian.org/src/chromium/139.0.7258.127-1/gpu/perftests/texture_upload_perftest.cc)

### Inferences
- On ANGLE/Metal on Apple Silicon (unified memory), glTexImage2D still copies at least once (into an MTLTexture/staging buffer), and ANGLE may add validation or format work. Zero-copy IOSurface binding avoids that and frees the GL thread, which is Laterna's frame-critical thread.
- A cheaper intermediate step, without hardware decode: keep software decode, drop sws_scale to RGBA, upload Y/U/V(/A) planes as R8/R16 textures with glTexSubImage2D into reused textures, and convert in a shader. Upload bytes fall about 2.7× (4:2:0 8-bit), and the CPU no longer converts colour. The same YUV shader is then reused once hardware zero-copy arrives.

### Gaps
- No current (2024–2026) measurements for Apple Silicon/ANGLE or Mesa of 1080p/4K RGBA upload time. Laterna would need its own micro-bench.
- No published decode-latency numbers (first frame after seek) for VT against software ProRes/H.264.
