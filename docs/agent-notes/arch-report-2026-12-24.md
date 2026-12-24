# The modules before the restructuring, 2026-12-24

The first output of `mise r arch:report` (docs/ARCHITECTURE.md, step 1b), at commit 58fefec. What the columns mean:
the head of `tools/arch-report.ts`.

```
module                                                 inside   surface  used  out   in files
laterna                                                   40%     0/306     -   19    0     3
laterna-algo-audio-beat                                  100%     25/58   84%    0    2     6
laterna-algo-audio-levels                                   -     13/25  100%    0    2     1
laterna-algo-audio-spectrum                                 -       7/7  100%    0    2     1
laterna-algo-camera                                         -     18/18   83%    0    1     0
laterna-algo-frametime                                   100%     46/52   93%    0    7     8
laterna-algo-keyframes                                   100%     60/72   97%    0    1     5
laterna-base-gl                                          100%   160/286   92%    0   10    12
laterna-base-gl/external                                  59%      6/60  100%    1    2     2
laterna-base-gl/pack                                      24%     10/14   80%    1    1     3
laterna-base-media                                        74%    78/215   79%    1    8     3
laterna-base-media/audio                                 100%     33/79   97%    0    7    10
laterna-base-media/video                                  69%    40/127   48%    2    1     5
laterna-base-media/video/gl                               24%      5/48  100%    5    1     5
laterna-base-media/video/hw                               44%     11/27  100%    3    3     4
laterna-base-media/video/picture                           0%     16/23   88%    2    3     2
laterna-control-apc                                       56%     22/97   68%    2    1     2
laterna-control-apc/layout                                43%      5/47   80%    6    1     5
laterna-control-editor                                    89%     19/76   47%    2    1    12
laterna-control-editor/ops                                88%     14/22   93%    1    1     4
laterna-control-renders                                   39%      5/66   80%    2    1     2
laterna-control-renders/audio_gains                       50%     13/23   54%    3    1     1
laterna-control-renders/thumbnails                        36%      5/25  100%    5    2     2
laterna-control-speed-editor                              39%     17/52   82%    1    1     4
laterna-control-web                                       42%    48/187   56%    4    1    15
laterna-control-web/messages                              11%     11/11  100%    4    1     4
laterna-control-web/ui_state                              21%     25/80   96%    9    2    10
laterna-core                                              88%   536/638   87%    3   10     0
laterna-core/api                                          30%   124/129   90%    6   26    11
laterna-core/api/command                                   4%     27/27   96%    6   21     8
laterna-core/ports                                         0%     18/19  100%    6   23     6
laterna-core/show                                         90%   380/473   84%    3   36    17
laterna-core/show/state                                   51%   173/204   89%    3   21    15
laterna-core/show/timeline                                51%     39/78   79%    3   13     7
laterna-core/testing                                       0%     14/17   57%    5    1     4
laterna-io-decklink                                       82%    13/126   69%    4    1     5
laterna-io-decklink/wizard                                91%      3/83   67%    2    1    13
laterna-io-syphon                                         36%      9/51   67%    2    1     4
laterna-render                                            50%      0/29     -    5    0     6
laterna-source                                           100%     18/18  100%    0   10     2
laterna-source-cables                                     97%  439/1982   18%    5    2     4
laterna-source-cables/cgl                                 50%    56/119   91%    4   31     9
laterna-source-cables/cgl/shader                          55%     32/45   94%    3   26     6
laterna-source-cables/engine                              75%    72/109   86%    6   67    12
laterna-source-cables/fonts                               80%     19/26   79%    1    3     5
laterna-source-cables/gltf_load                           19%     20/81   35%    5    1    12
laterna-source-cables/ops                                 49%  216/1571   55%   13    4     4
laterna-source-cables/ops/anim                            35%      3/51  100%    3    1     9
laterna-source-cables/ops/array                           24%    13/169   85%    3    3     1
laterna-source-cables/ops/array/access                    18%      1/19  100%    3    0    11
laterna-source-cables/ops/array/create                    16%      1/27  100%    3    0     8
laterna-source-cables/ops/array/edit                      15%      1/24  100%    3    0    19
laterna-source-cables/ops/array/math                      19%      1/36  100%    3    0    16
laterna-source-cables/ops/array/point_array               11%      1/11  100%    3    0     4
laterna-source-cables/ops/array/random                    20%      1/14  100%    3    0     5
laterna-source-cables/ops/array/vectors                   14%      1/32  100%    4    0    21
laterna-source-cables/ops/boolean                         22%      5/38  100%    3    4    17
laterna-source-cables/ops/cables                          13%      1/10  100%    3    0     5
laterna-source-cables/ops/color                           29%      1/11  100%    3    0     5
laterna-source-cables/ops/devices                         21%      1/16  100%    3    0     5
laterna-source-cables/ops/gl                              44%   118/766   56%   11    2     2
laterna-source-cables/ops/gl/canvas                       18%      1/18  100%    3    0     8
laterna-source-cables/ops/gl/geometry                     22%      5/13  100%    4    4     4
laterna-source-cables/ops/gl/gltf                         26%      1/29  100%    7    0     7
laterna-source-cables/ops/gl/image_compose                80%    30/175   80%    7    3     1
laterna-source-cables/ops/gl/image_compose/color          16%      1/23  100%    4    0    18
laterna-source-cables/ops/gl/image_compose/compose        10%      2/25  100%    8    1     8
laterna-source-cables/ops/gl/image_compose/filter         23%      1/29  100%    4    0    21
laterna-source-cables/ops/gl/image_compose/generate       27%      1/13  100%    3    0    11
laterna-source-cables/ops/gl/image_compose/key            18%       1/8  100%    3    0     7
laterna-source-cables/ops/gl/image_compose/math           19%       1/8  100%    2    0     7
laterna-source-cables/ops/gl/image_compose/noise          40%      1/25  100%    3    0    18
laterna-source-cables/ops/gl/image_compose/uv             22%      1/23  100%    3    0    19
laterna-source-cables/ops/gl/matrix                       27%      5/70  100%    3    2     0
laterna-source-cables/ops/gl/matrix/camera                40%      2/32  100%    3    1     8
laterna-source-cables/ops/gl/matrix/transform             22%      2/37  100%    3    1    23
laterna-source-cables/ops/gl/meshes                       15%    24/110   50%   10    1     6
laterna-source-cables/ops/gl/meshes/circle                12%       1/9  100%    6    0     2
laterna-source-cables/ops/gl/meshes/lines                  9%       1/9  100%    6    0     3
laterna-source-cables/ops/gl/meshes/point_cloud           11%      1/12  100%    7    0     2
laterna-source-cables/ops/gl/meshes/rectangle             13%      1/21  100%    8    0     5
laterna-source-cables/ops/gl/meshes/text_mesh             13%      2/15  100%    6    1     2
laterna-source-cables/ops/gl/pbr                          11%      1/35  100%    9    0     3
laterna-source-cables/ops/gl/phong                        37%      3/50  100%    5    0     0
laterna-source-cables/ops/gl/phong/lights                 42%      1/16  100%    4    0     6
laterna-source-cables/ops/gl/phong/materials              29%      1/33  100%    5    0     3
laterna-source-cables/ops/gl/render_geometry              18%      1/19  100%    6    0     4
laterna-source-cables/ops/gl/render_to_texture             8%       1/6  100%    6    0     2
laterna-source-cables/ops/gl/shader                       13%     13/51   54%    7    1     3
laterna-source-cables/ops/gl/shader/matcap_material       12%      1/10  100%    6    0     3
laterna-source-cables/ops/gl/shader/point_material        19%      1/15  100%    5    0     5
laterna-source-cables/ops/gl/shader_effects               16%      1/30  100%    5    0     7
laterna-source-cables/ops/gl/state                        15%      1/14  100%    4    0     8
laterna-source-cables/ops/gl/texture_effects              15%      1/20  100%    8    0    11
laterna-source-cables/ops/gl/textures                     24%    20/114   85%   12    7     2
laterna-source-cables/ops/gl/textures/color_texture        8%       1/5  100%    6    0     2
laterna-source-cables/ops/gl/textures/copy_texture         8%      1/22  100%    7    0     4
laterna-source-cables/ops/gl/textures/gradient_texture    29%      1/19  100%    3    0     3
laterna-source-cables/ops/gl/textures/text_texture        36%      2/39  100%    6    1     7
laterna-source-cables/ops/gl/textures/texture             21%      9/18  100%    5    9     4
laterna-source-cables/ops/html                            30%      4/13  100%    3    2     7
laterna-source-cables/ops/json                            31%      1/17  100%    3    0     4
laterna-source-cables/ops/math                            23%    12/146   75%    6    2     0
laterna-source-cables/ops/math/arithmetic                 28%      5/39  100%    2    4    14
laterna-source-cables/ops/math/compare                    16%      1/11  100%    4    0     9
laterna-source-cables/ops/math/expression                 29%      1/17  100%    3    0     2
laterna-source-cables/ops/math/geometry                   28%      1/30  100%    4    0    20
laterna-source-cables/ops/math/map                        15%      1/12  100%    4    0     6
laterna-source-cables/ops/math/over_time                  18%      1/17  100%    2    0     9
laterna-source-cables/ops/math/random                     19%      1/19  100%    3    0     5
laterna-source-cables/ops/number                          18%      2/44  100%    3    1    12
laterna-source-cables/ops/sidebar                         32%      1/30  100%    3    0    13
laterna-source-cables/ops/string                          20%      1/42  100%    4    0    21
laterna-source-cables/ops/timeline                        19%      1/38  100%    3    0    16
laterna-source-cables/ops/trigger                         18%      2/51  100%    4    1    24
laterna-source-cables/ops/ui                              28%      1/19  100%    2    0    13
laterna-source-cables/ops/value                           22%       1/8  100%    4    0     5
laterna-source-cables/ops/vars                            43%      2/33  100%    2    2    14
laterna-source-cables/ops/web_audio                       21%      1/12  100%    5    0     5
laterna-source-isf                                        46%     12/52   58%    4    2    10
laterna-source-isf/doc                                      -      7/19   86%    0    1     2
laterna-source-shadertoy                                   0%       2/2   50%    3    1     0
laterna-store-folder                                      25%     14/82   93%    2    1     8
laterna-store-folder/show_json                            12%      3/44  100%    4    1     5
laterna-switcher                                          41%  238/1234   60%    8    1     2
laterna-switcher/frames                                   40%     12/18  100%    1    5     2
laterna-switcher/me                                       26%     7/231  100%   17    1    23
laterna-switcher/multiview                                13%     10/21  100%    9    2     2
laterna-switcher/outputs                                  27%    34/112   97%    7    5    11
laterna-switcher/playing                                  27%    86/129   94%   10    7     3
laterna-switcher/playing/beat                             13%     28/51   96%    8    6     4
laterna-switcher/playing/songs                            14%     20/38   85%    8    5     3
laterna-switcher/render                                   29%     29/96  100%    7    5     3
laterna-switcher/render/identify                          18%      6/34  100%    5    1     3
laterna-switcher/render/mixer                             50%      7/12  100%    1    2     2
laterna-switcher/show                                      7%     13/48   85%   10    5     1
laterna-switcher/show/controls                             8%      6/40   83%    6    1     5
laterna-switcher/sound                                    47%    10/144   90%    7    2     9
laterna-switcher/source                                   25%    51/111   90%   14    5    10
laterna-switcher/switcher                                 21%    30/262   83%   18    4    18
laterna-switcher/switcher/measure                         27%      6/24  100%    4    2     2
laterna-switcher/switcher/setup                           10%      9/24   78%    5    2     2
laterna-switcher/testing                                  15%     22/33   18%    8    0     3
laterna/display                                           43%     11/29  100%    2    2     4
laterna/process                                           77%    29/112   69%    3    4     5
laterna/process/crash_report                              50%      3/20  100%    1    3     1
laterna/process/supervisor                                50%      5/33   80%    3    3     3
laterna/shell                                             30%      3/96  100%   18    1     8
laterna/shell/live                                         5%      1/11  100%   12    1     2
laterna/shell/output_windows                              20%      3/47  100%   10    1     4
laterna/wiring                                            12%     32/50   63%   33    3    10

scatter of a concept: the folders with a file or a type of its name
Timeline 12: laterna-control-web/ui_state, laterna-core/api, laterna-core/api/command, laterna-core/ports, laterna-core/show/timeline, laterna-core/testing, laterna-source-cables/engine, laterna-source-cables/ops/timeline, laterna-store-folder, laterna-switcher/me, laterna-switcher/playing, laterna-switcher/switcher
Music 7: laterna-control-web/ui_state, laterna-core/api, laterna-core/api/command, laterna-core/show/state, laterna-switcher/playing, laterna-switcher/playing/beat, laterna-switcher/switcher
Route 8: laterna-control-editor, laterna-control-web, laterna-core/api/command, laterna-core/show, laterna-source-cables/ops/number, laterna-source-cables/ops/trigger, laterna-source-cables/ops/ui, laterna-switcher/outputs
Surface 8: laterna-base-gl, laterna-base-gl/external, laterna-base-media/video/hw, laterna-core/api/command, laterna-core/show, laterna-io-syphon, laterna-switcher/outputs, laterna/wiring
Automix 2: laterna-core/show, laterna-switcher/me
Dsk 5: laterna-control-web/ui_state, laterna-core/api, laterna-core/api/command, laterna-core/show, laterna-switcher/me
Preset 4: laterna-core/show, laterna-core/show/state, laterna-core/show/timeline, laterna-source-cables/ops/number
Palette 2: laterna-core/show, laterna-source-cables/ops/color
Beat 8: laterna-algo-audio-beat, laterna-control-web/ui_state, laterna-core/api, laterna-core/api/command, laterna-core/show/state, laterna-core/show/timeline, laterna-switcher/playing/beat, laterna/wiring
Song 9: laterna-algo-audio-beat, laterna-control-web, laterna-control-web/ui_state, laterna-core/api, laterna-core/show/state, laterna-core/show/timeline, laterna-switcher/playing/songs, laterna-switcher/sound, laterna-switcher/switcher
```
