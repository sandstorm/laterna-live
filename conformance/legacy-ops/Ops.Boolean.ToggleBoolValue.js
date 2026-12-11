// Ops.Boolean.ToggleBoolValue: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (button/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 7b1abd02-3aad-4106-9848-7f4c3cfab6a9
const e=this.inValueBool("in bool"),t=this.outValueBool("out bool");e.changeAlways=!0,e.onChange=function(){t.set(!(1==e.get()))}
