// Ops.Trigger.SetNumberOnTrigger: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (button/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 9989b1c0-1073-4d5f-bfa0-36dd98b66e27
const e=this.inTriggerButton("Set"),t=this.inValueFloat("Number"),n=this.outTrigger("Next"),a=this.outValue("Out Value");a.changeAlways=!0,e.onTriggered=function(){a.set(t.get()),n.trigger()}
