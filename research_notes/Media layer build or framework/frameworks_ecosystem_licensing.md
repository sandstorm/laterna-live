# Media frameworks for a Rust live-video app: ecosystem, licensing, frame-exact control

Research date: 2026-12-19. About 20 searches/fetches. Many sources are docs.rs pages, official docs and mailing lists. Older material is marked with its year.

## 1. Rust bindings: maturity and maintenance

### Takeaway
The FFmpeg bindings are healthy. ffmpeg-next works but is explicitly maintenance-only and capped at FFmpeg 8.0. rsmpeg (FFmpeg 8.0 by default) and ffmpeg-the-third (FFmpeg 8.1) are more current. gstreamer-rs is official and current (0.25.x). The objc2 AVFoundation/VideoToolbox bindings exist (0.3.2) but are auto-generated, low-level and unsafe. Pure-Rust options cover only single codecs.

### Cited Findings
- ffmpeg-next: "currently in maintenance mode". It aims to support FFmpeg 3.4 through 8.0, and only the latest patch of each FFmpeg branch is supported. The maintainer will keep it compiling and fix bugs. New FFmpeg APIs need contributor PRs, and "API improvements are unlikely to be merged". It is a fork of the abandoned `ffmpeg` crate by meh. — [rust-ffmpeg GitHub README](https://github.com/zmwangx/rust-ffmpeg); [ffmpeg-next 9.0.0 docs.rs](https://docs.rs/crate/ffmpeg-next/9.0.0)
- ffmpeg-sys-next 8.1.0 has `ffmpeg_8_0` and `ffmpeg_8_1` feature flags, so the sys layer tracks 8.1. — [ffmpeg-sys-next 8.1.0](https://docs.rs/crate/ffmpeg-sys-next/8.1.0)
- ffmpeg-the-third is a fork of ffmpeg-next. Its version 5.0.0+ffmpeg-8.1 tracks FFmpeg 8.1 and supports FFmpeg 5 and later. — [ffmpeg-the-third docs.rs](https://docs.rs/crate/ffmpeg-the-third/latest)
- rsmpeg 0.18.0+ffmpeg.8.0: the `ffmpeg8` feature is on by default, and `ffmpeg6`/`ffmpeg7` can be chosen instead. Its docs cover source builds, vcpkg and installed-library builds. — [rsmpeg 0.18.0 docs.rs](https://docs.rs/crate/rsmpeg/0.18.0); [features](https://docs.rs/crate/rsmpeg/latest/features)
- Other FFmpeg wrappers: scuffle-ffmpeg supports "only the latest versions of ffmpeg (7.x.x)". ff-decode offers frame-by-frame decoding with seeking, and texture upload is left to the user. — [scuffle-ffmpeg](https://docs.rs/crate/scuffle-ffmpeg/latest); [ff-decode](https://docs.rs/crate/ff-decode/latest)
- GStreamer: FFmpeg 8.0 was released 2025-08-22. GStreamer 1.26.0 came out in March 2025. The gstreamer crate (official bindings, hosted on freedesktop GitLab) is at 0.25.x: Debian has 0.25.4 and Fedora rawhide 0.25.3. API levels are selected with `v1_26`-style features. — [FFmpeg n8.0 tag](https://ffmpeg.org/pipermail/ffmpeg-cvslog/2025-August/149746.html); [GStreamer 1.26 release](https://gstreamer.freedesktop.org/releases/1.26); [gstreamer 0.25.2 README](https://docs.rs/crate/gstreamer/0.25.2/source/README.md); [Debian tracker](https://tracker.debian.org/rust-gstreamer); [Fedora rust-gstreamer+v1_26](https://packages.fedoraproject.org/pkgs/rust-gstreamer/rust-gstreamer+v1_26-devel)
- libmpv: `libmpv-sys` and forks such as `radiance-libmpv` expose the render API, including `MPV_RENDER_API_TYPE_OPENGL` and `mpv_render_frame_info`. The render header warns that calling other libmpv functions from the render thread can deadlock. — [libmpv-sys docs.rs](https://docs.rs/libmpv-sys); [radiance-libmpv-sys render.h](https://docs.rs/crate/radiance-libmpv-sys/3.1.0/source/include/render.h)
- Apple: objc2-av-foundation 0.3.2 ("Bindings to the AVFoundation framework") and objc2-video-toolbox 0.3.2 are released together as the objc2 0.3.x family. lib.rs lists them as "unstable releases" (0.x). A separate `avplayer` crate wraps AVPlayer, AVPlayerLooper and AVAssetReader helpers. — [objc2-av-foundation](https://docs.rs/crate/objc2-av-foundation/latest/source/README.md); [objc2-video-toolbox](https://docs.rs/crate/objc2-video-toolbox/latest/features); [lib.rs objc2-video-toolbox](https://lib.rs/crates/objc2-video-toolbox); [avplayer crate](https://docs.rs/crate/avplayer/0.7.0/source/src/reader_extras.rs)
- Pure-Rust / single-codec in the Bevy world: bevy_movie_player (v0.6.2, Jan 2026) has an optional ffmpeg backend, which "requires system ffmpeg libraries, which can be a hard task on some platforms", and a pure-Rust `gv` feature. bevy_av1 uses dav1d for AV1. bevy_h264 is stale (Bevy 0.13). — [bevy_movie_player](https://rust-digger.code-maven.com/crates/bevy_movie_player); [bevy_av1](https://docs.rs/bevy_av1/latest/bevy_av1/all.html); [bevy_h264](https://docs.rs/bevy_h264)

### Inferences
- The thin FFmpeg layer is not on a dying binding. If ffmpeg-next's maintenance-only status becomes a problem, rsmpeg or ffmpeg-the-third are drop-in-level alternatives with similar API shapes, and the ~260-line decode thread would change little.
- Pure-Rust decoders (rav1d, openh264, `gv`) each cover one codec and none covers ProRes or HAP, so they cannot replace FFmpeg here.
- objc2 AVFoundation would mean writing raw Objective-C-style calls (AVAssetReader, CVPixelBuffer, IOSurface) in unsafe Rust. That is feasible but macOS-only, so Linux would still need FFmpeg: two backends.

### Gaps
- No date for the last ffmpeg-next commit or release (the page showed 655 commits, no date). Whether ffmpeg-next 9.1, which the project uses, adds 8.1 support was not confirmed.
- I did not verify the maintenance state of libmpv2 / libmpv-rs, or rav1d's or the openh264 crate's current versions.

## 2. Licensing

### Takeaway
FFmpeg built without `--enable-gpl` is LGPL 2.1+. Every decoder this project needs (H.264, HEVC, ProRes, HAP, VP9, AV1 via dav1d, DNxHD) is native or BSD and needs no GPL. x264 and x265 are encoders, not needed for decode. Homebrew's ffmpeg, however, is built with `--enable-gpl`, so a shipped bundle should use its own LGPL build. GStreamer core, base and good are LGPL. mpv is GPL by default and LGPL only with `-Dgpl=false`. Apple frameworks come with the OS.

### Cited Findings
- FFmpeg is LGPL 2.1 or later. Optional parts are GPL 2+, and "if those parts get used the GPL applies to all of FFmpeg". None is on by default; it takes `--enable-gpl`. `--enable-version3` moves to (L)GPLv3. Nonfree libraries make the binary "unredistributable". FFmpeg is not offered under any proprietary license. — [FFmpeg legal](https://www.ffmpeg.org/legal.html); [FFmpeg LICENSE.md 8.0](https://ffmpeg.org/doxygen/8.0/md_LICENSE.html)
- GStreamer core is LGPL. Its plugin modules accept no GPL code, but LGPL plugins that use an external GPL library are accepted. Plugins with known patent issues stay out of core, base and good and go to ugly. New plugins incubate in bad. Good and base exist so that distributors "generally don't need to think about licensing conflicts". — [GStreamer licensing advisory](https://gstreamer.freedesktop.org/documentation/application-development/appendix/licensing.html); [GStreamer licensing FAQ](https://gstreamer.freedesktop.org/documentation/frequently-asked-questions/licensing.html); [GStreamer legal FAQ](https://gstreamer.freedesktop.org/documentation/frequently-asked-questions/legal.html)
- mpv: "GPLv2 'or later' by default, LGPLv2.1 'or later' with -Dgpl=false". LGPL mode is intended for libmpv, and the CLI is not recommended in that mode. It drops jack, DVD, CDDA, DVB, CACA and the legacy direct3d VO. `client.h` is always ISC. — [mpv Copyright](https://raw.githubusercontent.com/mpv-player/mpv/master/Copyright); [Debian mpv 0.41 Copyright](https://sources.debian.org/src/mpv/0.41.0-2/Copyright)
- ofxHapPlayer (the HAP reference player for openFrameworks, by Tom Butterworth) is FreeBSD-licensed. — [ofxHapPlayer](https://github.com/bangnoise/ofxHapPlayer)

### Inferences
- LGPL compliance for a macOS app bundle and a Linux binary: link FFmpeg dynamically (dylibs in `Contents/Frameworks`, or the distro's libav* on Linux), ship its license and source offer, and let users swap the dylibs. The same holds for GStreamer, and for libmpv built LGPL, which itself sits on FFmpeg, so it adds a licence layer instead of removing one.
- Codec patents (H.264/HEVC) are a separate matter from copyright licences. AVFoundation/VideoToolbox avoids that question on macOS because Apple's OS decoders are licensed. On Linux, VA-API drivers or software decoders carry the usual uncertainty, which FFmpeg, GStreamer and mpv all share.

### Gaps
- No source fetched that confirms Homebrew's current ffmpeg formula configure flags (`--enable-gpl`). This is background knowledge to verify with `ffmpeg -buildconf` on the owner's machine.
- No authoritative statement on ProRes or HAP patent or licensing terms for decoders. HAP's spec is open (Vidvox). Apple's ProRes licensing applies to encoders and official SDK use, but I found no citable source.

## 3. Deployment

### Takeaway
Bundling a few FFmpeg dylibs is the simplest of the options. GStreamer on macOS means a large framework of many dylibs and plugins, with a documented history of signing and notarization friction and Rust-specific install_name problems. AVFoundation needs no bundling.

### Cited Findings
- GStreamer-rs in a bundled macOS (Tauri) app loaded libraries from the system GStreamer install instead of the bundled Frameworks, which caused "code signature not valid for use in process" (Team ID) errors. — [GStreamer Discourse](https://discourse.gstreamer.org/t/gstreamer-library-loading-issue-on-macos-team-ids-and-path-conflicts-code-signature-not-valid-for-use-in-process/3313)
- Rust binaries lack header padding for `install_name_tool`. The fix is `-Wl,-headerpad_max_install_names`. A separate write-up describes a full sign and notarize workflow for bundling GStreamer and says Apple's requirements clash with GStreamer's own documentation (2025). — [altunenes: gstmac](https://altunenes.github.io/posts/gstmac); [altunenes: Tauri + GStreamer](https://altunenes.github.io/posts/taurigst)
- 2016–2017: `codesign --deep` failed on nested GStreamer.framework with "unsealed contents", and notarization rejected it over the Info.plist (missing CFBundleExecutable). — [GNOME Bugzilla 772035](https://bugzilla.gnome.org/show_bug.cgi?id=772035); [gstreamer-bugs 2016](https://lists.freedesktop.org/archives/gstreamer-bugs/2016-September/184516.html)
- Bundled Mach-O files are best signed inside-out, deepest first. The `apple-codesign` crate signs and staples in pure Rust. — [cargo-truce codesign.rs](https://docs.rs/crate/cargo-truce/0.49.2/source/src/util/codesign.rs); [apple-codesign](https://docs.rs/crate/apple-codesign/^0.15.0)
- Third-party evidence that system FFmpeg is a deployment burden: "requires system ffmpeg libraries, which can be a hard task on some platforms". — [bevy_movie_player](https://rust-digger.code-maven.com/crates/bevy_movie_player)
- ofxHapPlayer bundles its libraries (FFmpeg libavformat/libavcodec, snappy) on macOS and Windows and uses system packages on Linux. That is the same split this project would use. — [ofxHapPlayer](https://github.com/bangnoise/ofxHapPlayer)

### Inferences
- A trimmed LGPL FFmpeg build (`--disable-everything` plus the needed demuxers and decoders: mov, matroska, mp4; h264, hevc, prores, hap, vp9, dnxhd, libdav1d; videotoolbox hwaccel) gives a few small dylibs (libavformat, libavcodec, libavutil, libswscale) that are easy to sign. rsmpeg's documented source-build flow fits this. With GStreamer you would bundle core, base, good and gst-libav, and gst-libav still contains FFmpeg, so you would bundle both.
- On Linux, distro libav* packages (current setup) and distro GStreamer are both easy. The difference is mostly on macOS.

### Gaps
- No measured sizes for a minimal GStreamer.framework compared with a trimmed FFmpeg build.

## 4. Frame-exact seeking and seamless looping (pull vs push)

### Takeaway
Only FFmpeg (and AVAssetReader, which also pulls) give the "give me frame t, block" pull model directly. GStreamer and mpv, and AVPlayer, are clock-driven push pipelines. Exactness and gapless loops there are reached through ACCURATE/segment seeks, hr-seek or tolerance-zero seeks, with a record of bugs and edge cases. For a conformance render, the existing decode-to-target over FFmpeg is the most controllable design.

### Cited Findings
- GStreamer: a flushing segment seek starts seamless looping, and a non-flushing one continues it on SEGMENT_DONE. The ACCURATE flag seeks exactly, not to the keyframe, but "may be considerably slower". — [GStreamer seeking design](https://gstreamer.freedesktop.org/documentation/design/seeking.html); [gstsegment / GstSeekFlags header](https://co2.aos.wisc.edu/data/amuttaqin/lpt-python-public-master/env/include/gstreamer-1.0/gst/gstsegment.h)
- GStreamer looping pattern: ACCURATE|SEGMENT|FLUSH first, then re-seek on SEGMENT_DONE (2020, audio). — [gstreamer-devel 2020](https://lists.freedesktop.org/archives/gstreamer-devel/2020-November/076689.html)
- GStreamer bugs: accurate seeks on MPEG-TS were seconds off after 1.4.5 (fixed, 2016). Gapless playback halted after a seek (fixed). In Dec 2023, gapless video looping in gst-play froze at the end, and no clear answer was found. — [Bug 763262](https://bugzilla.gnome.org/show_bug.cgi?id=763262); [Bug 750013](https://bugzilla.gnome.org/show_bug.cgi?id=750013); [gstreamer-devel 2023](https://lists.freedesktop.org/archives/gstreamer-devel/2023-December/081934.html)
- AVFoundation: `seek(to:)` is "tuned for speed rather than precision". `seek(to:toleranceBefore:toleranceAfter:)` with zeros gives "sample-accurate" seeking. — [Apple: controlling transport behavior](https://developer.apple.com/documentation/avfoundation/controlling-the-transport-behavior-of-a-player.md)
- AVFoundation in practice: developers report zero-tolerance seeks still not giving the right frame into a Metal texture. Seeks are not exact on variable-frame-rate video and repeat frames. Workarounds are a coarse seek followed by a zero-tolerance seek, or a frame-time table from AVSampleCursor. — [Apple forums 96291](https://developer.apple.com/forums/thread/96291); [Apple forums 734841](https://developer.apple.com/forums/thread/734841)
- AVAssetReader: `timeRange` sets the range to read. A 2019-era comment says Apple documented no reliable way to loop or seek with it, since a reader cannot be re-positioned and a new one must be made. — [Apple: AVAssetReader.timeRange](https://developer.apple.com/documentation/avfoundation/avassetreader/timerange.md); [Apple forums 119613](https://developer.apple.com/forums/thread/119613)
- mpv: `--hr-seek` gives exact seeks. `loop-file` and `ab-loop` exist. The render API reports the next frame through `mpv_render_frame_info`. — [mpv manual (Debian)](https://manpages.debian.org/unstable/mpv/mpv.1.en.html); [libmpv-sys](https://docs.rs/libmpv-sys)
- OBS's FFmpeg-based media source needed fixes for "video looping on short files", for hardware frames not transferred for the last frames, and for a paused playback thread looping endlessly. — [OBS media-playback commit log](https://git.tjdev.de/mirror/obs-studio/commits/commit/19a0afe5268f55cf360b8c6ce324991ae92ea5cc/deps/media-playback)
- openFrameworks: gapless looping needed a separate experimental addon, ofxGaplessVideo (AVFoundation on macOS, GStreamer on Linux). — [ofxGaplessVideo](https://www.github.com/urshofer/ofxGaplessVideo)

### Inferences
- The conformance contract ("`frame_at(t)` blocks until that exact frame; times keep running across loops") is a pull contract. With FFmpeg it is direct: av_seek_frame to the keyframe before t, decode until pts ≥ t, wrap t modulo duration. GStreamer would need appsink plus pausing and ACCURATE flushing seeks for every backward jump. mpv's render API is driven by its own clock and has no documented blocking "frame at t" call. AVPlayer is clock-driven. AVAssetReader pulls, but must be rebuilt for every backward seek or loop.
- Seamless looping in live mode is easiest done the way the current code does it: decode ahead across the wrap, keeping a small queue of frames for times t+δ modulo duration, or open a second decoder at 0 near the end. Frameworks offer loop flags, but the reports above show edge cases on short files and at the end.
- Even in AVFoundation-based tools, gapless looping took custom work (ofxGaplessVideo). Owning this logic is normal.

### Gaps
- I found no authoritative statement that mpv `loop-file` is gapless for video, or how hr-seek behaves through the render API.
- No direct evidence on how gapless AVPlayerLooper is for video. It is designed for it (it uses AVQueuePlayer item templates), but I fetched no source.

## 5. Codec coverage, including HAP on the GPU

### Takeaway
FFmpeg covers every codec on the list in software on both OSes. VideoToolbox (directly or through FFmpeg's hwaccel) adds hardware H.264, HEVC and, on Apple Silicon, ProRes. GStreamer's HAP is just FFmpeg (avdec_hap) and is reported to fail in pipelines. Fast HAP the way VJ apps do it needs custom code on any framework: demux the packet, Snappy-decompress, upload the DXT/BC blocks as a compressed GL texture. FFmpeg's demuxer makes that easy; its hap decoder outputs CPU RGBA instead.

### Cited Findings
- FFmpeg's hap decoder handles Hap1, Hap5, HapY, HapA and HapM and decompresses textures on the CPU, in parallel slices. — [FFmpeg hapdec.c 8.0](https://ffmpeg.org/doxygen/8.0/hapdec_8c_source.html)
- In 2015 Tom Butterworth, HAP co-author, argued on ffmpeg-devel for an API that exposes compressed GPU-native textures, since the benefit is less bandwidth to the GPU and less GPU memory. FFmpeg has no such frame format. — [ffmpeg-devel 2015 "shared api for exposing a texture"](https://ffmpeg.org/pipermail/ffmpeg-devel/2015-May/173199.html); [ffmpeg-devel 2013 Hap codec](https://lists.ffmpeg.org/pipermail/ffmpeg-devel/2013-March/141021.html)
- ofxHapPlayer depends on libavformat and libavcodec plus snappy. It exposes only `getTexture()`; `getPixels()` returns NULL. Hap Q needs a shader for YCoCg. — [ofxHapPlayer](https://github.com/bangnoise/ofxHapPlayer); [d3cod3 fork](https://github.com/d3cod3/ofxHapPlayer)
- GStreamer: `avdec_hap` comes from gst-libav, i.e. FFmpeg. A maintainer said GStreamer "doesn't have full HAP support implemented on all elements involved", and Hap1 playback failed while VLC and mpv played the file. — [Cinder forum: GStreamer with HAP](https://discourse.libcinder.org/t/gstreamer-with-hap/1446)
- FFmpeg 8.0 added Vulkan compute codecs: FFv1 encode and decode, ProRes RAW decode. Vulkan VP9 decode and VAAPI VVC decode were also added. Full ProRes on Vulkan was announced for the next minor release. It also added native ProRes RAW and APV decoders. — [LWN FFmpeg 8.0](https://lwn.net/Articles/1034813); [FFmpeg 8.0 release mail](https://ffmpeg.org/pipermail/ffmpeg-devel/2025-August/347856.html); [ubuntuhandbook](https://ubuntuhandbook.org/index.php/2025/08/ffmpeg-8-0-released-apv-prores-raw-decoder/)
- VDMX's guidance: H.264 hardware acceleration "typically covers only one or two streams at a time". HAP suits three or more HD layers, 4K and up, and alpha. ProRes suits one or two layers. For alpha use HAP Alpha, HAP Q Alpha or ProRes 4444. — [VDMX video codecs](https://docs.vidvox.net/vdmx/vdmx_video_codecs.html)
- TouchDesigner decodes Hap, Hap Q and Hap R and NotchLC. Very high-resolution HAP still costs significant CPU decode time, so chunked encoding is recommended. Hardware decode is NVIDIA-only. — [TouchDesigner Hap](https://derivative.ca/UserGuide/Hap); [Movie File In TOP](https://derivative.ca/UserGuide/Movie_File_In_TOP); [NotchLC](https://derivative.ca/UserGuide/NotchLC)

### Inferences
- Coverage by path, for this project:
  - FFmpeg: H.264, HEVC, ProRes (incl. 4444 alpha), HAP (CPU), VP9 alpha (alpha needs libvpx-vp9 or the side-data path, not the native vp9 decoder), AV1 (dav1d), DNxHR. Works on both OSes.
  - VideoToolbox: hardware H.264, HEVC (incl. alpha), ProRes on Apple Silicon. No HAP, VP9 alpha or DNxHR.
  - GStreamer: same as FFmpeg through gst-libav, with HAP unreliable.
  - mpv: FFmpeg's decoders, and it owns the GL rendering.
- HAP's point is GPU DXT upload. Doing it means taking AVPackets from libavformat, decoding Snappy and the HAP section headers yourself (small), and uploading with `glCompressedTexImage2D`. One catch: GLES 3 core has no S3TC/BPTC; it needs `GL_EXT_texture_compression_s3tc`, and BPTC (HAP R) needs `GL_EXT_texture_compression_bptc`. ANGLE on Metal exposes these on Apple Silicon (verify on the owner's machine). No framework does this for you.
- For the conformance mode, Chrome's own decode is FFmpeg software for most codecs. Matching Chrome frame for frame argues for keeping CPU FFmpeg decode there, with hwaccel only in live mode.

### Gaps
- I did not confirm that FFmpeg's VideoToolbox hwaccel supports ProRes decode, or which FFmpeg version added it. Search results did not mention it.
- No citable source for HAP DXT through ANGLE's extensions, or whether Chrome plays HAP at all (it does not, as far as known: inference).

## 6. What comparable tools use

### Takeaway
The norm among live and creative tools is to own a thin player layer over FFmpeg (TouchDesigner, OBS, ofxHapPlayer, Bevy plugins) or over AVFoundation on macOS (VDMX), often with separate HAP code. Whole frameworks (GStreamer) show up mainly as cross-platform defaults in creative-coding libraries (openFrameworks on Linux, Processing), and HAP and gapless looping then need addons.

### Cited Findings
- TouchDesigner uses FFmpeg in Movie File In/Out TOP and other audio/video nodes. Builds from 2023.30000 on, including 2025.Official, "use a modified FFmpeg from the release/7.1 branch". — [TouchDesigner FFmpeg](https://derivative.ca/UserGuide/FFmpeg)
- VDMX "uses AVFoundation for playback and encoding", plus its own HAP support. FFmpeg is recommended only for transcoding. — [VDMX video codecs](https://docs.vidvox.net/vdmx/vdmx_video_codecs.html)
- OBS's Media Source uses FFmpeg via `deps/media-playback`, its own decode thread. Hardware decode depends on OBS's shipped FFmpeg build and probes hwaccel types in order. — [OBS issue 10213](https://github.com/obsproject/obs-studio/issues/10213); [obs-ffmpeg-source.c](https://sources.debian.org/src/obs-studio/30.2.3%2Bdfsg-3/plugins/obs-ffmpeg/obs-ffmpeg-source.c)
- openFrameworks' ofVideoPlayer used QuickTime (now AVFoundation) on macOS and GStreamer (`ofGstVideoPlayer`) on Linux. HAP comes from ofxHapPlayer (FFmpeg demux plus its own HAP) or ofxHAPAVPlayer (AVFoundation, macOS only). — [ofVideoPlayer docs](https://openframeworks.cc/documentation/video/ofVideoPlayer); [ofGstVideoPlayer](https://openframeworks.cc/ja/documentation/video/ofGstVideoPlayer/); [ofxHAPAVPlayer](https://github.com/autr/ofxHAPAVPlayer)
- Processing's video library is GStreamer-based. — [processing-video wiki](https://github.com/processing/processing-video/wiki)
- mpv, xine and VLC use libavcodec as their main decoding engine. — [Wikipedia: Libavcodec](https://en.wikipedia.org/wiki/Libavcodec)
- Resolume's native codec is DXV, a DXT-based GPU codec like HAP. A secondary blog says Resolume, TouchDesigner, MadMapper, disguise, Ventuz and Millumin "decode through their own internal pipelines". — [projectileobjects 2025](https://projectileobjects.com/2025/11/28/resolume-vs-vdmx-vs-madmapper-vs-touchdesigner-which-live-visuals-software-and-why/); [limeartgroup codecs 2026](https://limeartgroup.com/must-have-video-codecs-every-vj-has-to-install/)

### Inferences
- Among the professional live tools with documentation (TouchDesigner, VDMX, OBS), none uses a high-level player framework such as GStreamer or libmpv for clip playback in its compositor. Each wraps FFmpeg or AVFoundation with its own decode thread and texture path, and adds its own GPU-codec path (HAP, DXV, NotchLC). Laterna's current design, a thin own layer over FFmpeg, is the norm.
- Likely improvements without a framework switch: (1) a HAP fast path (FFmpeg demux, own Snappy, compressed texture upload); (2) VideoToolbox hwaccel on macOS and VA-API on Linux in live mode for H.264, HEVC and ProRes, with CVPixelBuffer→IOSurface→GL interop as a further step; (3) a self-built LGPL FFmpeg for the macOS bundle; (4) optionally move to rsmpeg or ffmpeg-the-third if ffmpeg-next lags FFmpeg 8.1 and later.

### Gaps
- I found no primary source for Resolume, Millumin, MadMapper, HeavyM, Blender, Kdenlive/MLT, vvvv gamma or nannou internals. It is known from background but not verified here that Blender and MLT use FFmpeg, and vvvv gamma's VL.Video uses Media Foundation on Windows. These should be treated as unverified.
