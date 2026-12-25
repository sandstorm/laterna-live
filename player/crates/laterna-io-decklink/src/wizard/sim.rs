//! A DeckLink Duo 2 without hardware, for trying the wizard: its describe text and its modes.

use crate::devices::parse;
use crate::Mode;

/// The modes of a Duo 2 device, as the shim's lines.
const SIM_MODES: &str = "device\t0\tDeckLink Duo (1)\t1\t0\t0
mode\t525i59.94 NTSC\tntsc\t720\t486\t1001\t30000\tbgra
mode\t625i50 PAL\tpal \t720\t576\t1000\t25000\tbgra
mode\t1080p23.98\t23ps\t1920\t1080\t1001\t24000\tbgra
mode\t1080p24\t24ps\t1920\t1080\t1000\t24000\tbgra
mode\t1080p25\tHp25\t1920\t1080\t1000\t25000\tbgra
mode\t1080p29.97\tHp29\t1920\t1080\t1001\t30000\tbgra
mode\t1080p30\tHp30\t1920\t1080\t1000\t30000\tbgra
mode\t1080p50\tHp50\t1920\t1080\t1000\t50000\tyuv
mode\t1080p59.94\tHp59\t1920\t1080\t1001\t60000\tyuv
mode\t1080p60\tHp60\t1920\t1080\t1000\t60000\tyuv
mode\t1080i50\tHi50\t1920\t1080\t1000\t25000\tbgra
mode\t1080i59.94\tHi59\t1920\t1080\t1001\t30000\tbgra
mode\t1080i60\tHi60\t1920\t1080\t1000\t30000\tbgra
mode\t720p50\thp50\t1280\t720\t1000\t50000\tbgra
mode\t720p59.94\thp59\t1280\t720\t1001\t60000\tbgra
mode\t720p60\thp60\t1280\t720\t1000\t60000\tbgra
";

pub(super) fn sim_modes() -> Vec<Mode> {
    parse(SIM_MODES).remove(0).modes
}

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
