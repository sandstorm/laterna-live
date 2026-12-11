// Ops.String.StringOld2New: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (button/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 77193bdc-9769-41da-95e1-51afcaad0274
const e=this.inValueString("String"),t=this.outString("Result");e.onChange=function(){t.set(e.get())}
