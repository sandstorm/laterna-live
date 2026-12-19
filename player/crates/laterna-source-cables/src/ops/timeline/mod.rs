//! Ops.TimeLine.*: read and control the patch timer (patch.timer) that drives animated ports.

mod anim;
mod anim_get_value;
mod auto_play;
mod goto_frame;
mod time_line_frame;
mod time_line_length;
mod time_line_loop;
mod time_line_overwrite;
mod time_line_play;
mod time_line_player;
mod time_line_rewind;
mod time_line_set_time;
mod time_line_time;
mod time_line_toggle_play;
mod timeline_config;
mod timeline_value;

use crate::ops::Registry;
use anim::anim;
use anim_get_value::anim_get_value;
use auto_play::auto_play;
use goto_frame::goto_frame;
use time_line_frame::time_line_frame_v2;
use time_line_length::time_line_length;
use time_line_loop::time_line_loop;
use time_line_overwrite::time_line_overwrite;
use time_line_play::time_line_play;
use time_line_player::time_line_player;
use time_line_rewind::time_line_rewind;
use time_line_set_time::time_line_set_time;
use time_line_time::time_line_time;
use time_line_toggle_play::time_line_toggle_play;
use timeline_config::timeline_config;
use timeline_value::timeline_value;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.TimeLine.Anim", anim);
    r.insert("Ops.TimeLine.AnimGetValue", anim_get_value);
    r.insert("Ops.TimeLine.AutoPlay", auto_play);
    r.insert("Ops.TimeLine.GotoFrame", goto_frame);
    r.insert("Ops.TimeLine.TimelineConfig", timeline_config);
    r.insert("Ops.TimeLine.TimeLineFrame_v2", time_line_frame_v2);
    r.insert("Ops.TimeLine.TimeLineLength", time_line_length);
    r.insert("Ops.TimeLine.TimeLineLoop", time_line_loop);
    r.insert("Ops.TimeLine.TimeLineOverwrite", time_line_overwrite);
    r.insert("Ops.TimeLine.TimeLinePlay", time_line_play);
    r.insert("Ops.TimeLine.TimeLinePlayer", time_line_player);
    r.insert("Ops.TimeLine.TimeLineRewind", time_line_rewind);
    r.insert("Ops.TimeLine.TimeLineSetTime", time_line_set_time);
    r.insert("Ops.TimeLine.TimeLineTime", time_line_time);
    r.insert("Ops.TimeLine.TimeLineTogglePlay", time_line_toggle_play);
    r.insert("Ops.TimeLine.TimelineValue", timeline_value);
}
