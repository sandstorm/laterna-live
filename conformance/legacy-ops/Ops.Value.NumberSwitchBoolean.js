// Ops.Value.NumberSwitchBoolean: old op, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (archiv/led-installation-control/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 637c5fa8-840d-4535-96ab-3d27b458a8ba
const e=this,t=e.inValueBool("Boolean"),a=e.inValue("Value true",1),n=e.inValue("Value false",0),r=e.outValue("Result");t.onChange=a.onChange=n.onChange=function(){t.get()?r.set(a.get()):r.set(n.get())},e.setPortGroup("Output Values",[a,n])
