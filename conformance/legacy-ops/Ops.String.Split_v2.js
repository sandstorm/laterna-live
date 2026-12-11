// Ops.String.Split_v2: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in tob-har/AYB-cables (button/js/patch.js); cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 3585e0c5-f738-43e9-aa96-8582d1ea97dd
const e=this.inStringEditor("Input String","1,2,3"),t=this.inString("Separator",","),n=this.inBool("Split Lines",!1),a=this.outArray("Result");function r(){let r=e.get();if(r){let e;e=n.get()?r.split("\n"):r.split(t.get()),a.set(e)}}t.onChange=e.onChange=r,r(),n.onChange=(()=>{t.setUiAttribs({greyout:n.get()}),r()})
