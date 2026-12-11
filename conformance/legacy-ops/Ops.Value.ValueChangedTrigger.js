// Ops.Value.ValueChangedTrigger: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in faktis/kaleido; cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 9f353fcc-da0b-4af8-ae5c-4edd256fc9e3
const e=this;const t={};const n=e.inFloat("Value",0),i=e.inTrigger("Execute"),r=e.outTrigger("trigger");let a=false;i.onTriggered=function(){if(a){a=false;r.trigger()}};n.onChange=function(){a=true}};
