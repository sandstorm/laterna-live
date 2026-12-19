# Syphon (vendored subset)

The server/client core of [Syphon-Framework](https://github.com/Syphon/Syphon-Framework) at commit
`f4761677a45b8034a3c2069ec0f3d2553da81fba`, copied unchanged (BSD-2-Clause, see License.txt).

Only the parts that don't need OpenGL or Metal: discovery (SyphonServerDirectory), the IOSurface
server/client base classes and the messaging between them. The player renders with ANGLE and shares
frames through the server's IOSurface itself (`native/syphon_shim.m`, `src/lib.rs` of laterna-io-syphon),
so the framework's OpenGL/Metal renderers aren't needed. The crate's `build.rs` compiles these files with
the `cc` crate on macOS (the laterna binary's feature `syphon`, on by default); no Xcode project or Syphon.framework.

To update: copy the same files from a newer checkout and change the commit above.
