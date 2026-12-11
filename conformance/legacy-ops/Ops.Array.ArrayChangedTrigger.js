// Ops.Array.ArrayChangedTrigger: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (button/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: bb55860d-a186-4e39-9542-8d21185e7e12
const e=this.inArray("Array"),t=this.outTrigger("Changed Trigger"),n=this.outArray("New Array");e.onChange=function(){n.set(e.get()),t.trigger()}
