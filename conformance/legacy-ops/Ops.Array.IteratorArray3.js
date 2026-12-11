// Ops.Array.IteratorArray3: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (button/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 3f7db864-7409-418f-8c03-b2c966c050b3
const e=this,t=e.inTrigger("Execute"),n=e.inArray("Array"),a=e.inValue("Step"),r=e.outTrigger("Trigger"),o=e.outValue("Index"),s=e.outValue("Value 1"),i=e.outValue("Value 2"),l=e.outValue("Value 3");var c=n.get()||[],u=1;a.onChange=b,b();var d=0;function b(){(u=a.get()||1)<1&&(u=1),u*=3}n.onChange=function(){c=n.get()||[]},t.onTriggered=function(){d=0;for(var e=0,t=c.length;e<t;e+=u)o.set(d),s.set(c[e+0]),i.set(c[e+1]),l.set(c[e+2]),r.trigger(),d++}
