//! The patch graph: ops, ports, links and the per-frame loop.
//! Semantics follow cables core (core_patch.js, core_port.js, core_link.js):
//!  - setting a port only does something when the value changed (arrays always count as changed)
//!  - an out port pushes its value through all links immediately, which runs onChange on the
//!    receiving ops synchronously
//!  - triggers call the linked in-ports in link order, synchronously
//!  - every frame runs onAnimFrame on registered ops, in registration (op creation) order

mod builder;
mod frame;
mod graph;
mod limits;
mod load;
mod named;
mod op;
mod port;
mod random;
mod timeline;
mod value;
mod vars;

pub use builder::Builder;
pub use graph::Engine;
pub use limits::{MAX_CELLS, MAX_ELEMENTS, MAX_TEXT, MAX_TRIES};
pub use load::LoadReport;
pub use op::{Constructor, Op, OpSlot};
pub use port::{Dir, Kind, Port};
pub use random::{Lcg, RANDOM_TEXTURE_SEED, random_draws};
pub use timeline::{AnimRef, AnimatedPort, TIMER_START_EPS, TimelineState};
pub use value::{OpId, PortId, Value};
pub use vars::{VarListener, Vars, var_key};

