// Ops.Boolean.TriggerBoolean: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in sabrif31/cablesGL; cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 31f65abe-9d6c-4ba6-a291-ef2de41d2087
const e=this;const t={};var n=e.inTriggerButton("True");var a=e.inTriggerButton("false");var r=e.outValueBool("Result");n.onTriggered=function(){r.set(true)};a.onTriggered=function(){r.set(false)}};
