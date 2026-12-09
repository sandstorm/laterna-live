// Ops.Value.ToggleNumber: old op, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (AYB-XYcolor-MQTT-client-090721/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 400eea7d-5a68-4dda-a94d-2bb2ee7c2331
const e=this.inValueBool("Use Value 1",!1),t=this.inValue("Value 0",0),a=this.inValue("Value 1",1),n=this.outValue("Out Value",0);function r(){e.get()?n.set(a.get()):n.set(t.get())}t.onChange=r,a.onChange=r,e.onChange=r
