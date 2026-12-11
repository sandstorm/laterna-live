// Ops.Value.SwitchNumberOnTrigger: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in positlabs/lightpaint-live-cables; cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 338032c5-bf47-454b-8ae1-cd91f17e5c5b
const A=this;const e={};var t=[];var n=A.outValue("Value");var g=A.outValue("Last Value");var o=A.outTrigger("Triggered");var a=[];var i=[];function B(){g.set(n.get());n.set(a[this.slot].get());o.trigger()}var r=8;for(var s=0;s<r;s++){var C=A.addInPort(new CABLES.Port(A,"Trigger "+s,CABLES.OP_PORT_TYPE_FUNCTION));C.slot=s;C.onTriggered=B.bind(C);var l=A.addInPort(new CABLES.Port(A,"Value "+s,CABLES.OP_PORT_TYPE_VALUE));a.push(l)}var E=A.inValueString("Default Value");n.set(E.get());g.set(E.get());E.onChange=function(){g.set(n.get());n.set(E.get())}};
