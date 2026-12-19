//! A DeckLink Duo 2 without hardware, for trying the wizard: its describe text and mode list.

/// `laterna devices decklink`'s mode lines of a Duo 2 device.
pub(super) const SIM_MODES: &str = "    525i59.94 NTSC ntsc   720x486     29.970 fps
    625i50 PAL     pal    720x576     25.000 fps
    1080p23.98     23ps  1920x1080    23.976 fps
    1080p24        24ps  1920x1080    24.000 fps
    1080p25        Hp25  1920x1080    25.000 fps
    1080p29.97     Hp29  1920x1080    29.970 fps
    1080p30        Hp30  1920x1080    30.000 fps
    1080p50        Hp50  1920x1080    50.000 fps  (YUV only: no keying)
    1080p59.94     Hp59  1920x1080    59.940 fps  (YUV only: no keying)
    1080p60        Hp60  1920x1080    60.000 fps  (YUV only: no keying)
    1080i50        Hi50  1920x1080    25.000 fps
    1080i59.94     Hi59  1920x1080    29.970 fps
    1080i60        Hi60  1920x1080    30.000 fps
    720p50         hp50  1280x720     50.000 fps
    720p59.94      hp59  1280x720     59.940 fps
    720p60         hp60  1280x720     60.000 fps
";

/// A Duo 2 as the driver reports it (four devices list in the order 1, 3, 2, 4).
pub(super) fn sim_describe(profile: &str) -> String {
    let profiles = |dev: usize| {
        ["4dhd", "2dfd"].iter().map(|p| format!("profile\t{dev}\t{p}\t{}\n", (*p == profile) as u8)).collect::<String>()
    };
    let names: &[usize] = if profile == "2dfd" { &[1, 2] } else { &[1, 3, 2, 4] };
    names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (duplex, ext) = if profile == "2dfd" { ("dxfu", 1) } else { ("dxha", 0) };
            let sub = n - 1;
            let count = names.len();
            format!("device\t{i}\tDeckLink Duo ({n})\tDeckLink Duo 2\t{sub}\t{count}\t{duplex}\t{profile}\t{ext}\t0\t1\t{}\n{}", 1000 + i, profiles(i))
        })
        .collect()
}
