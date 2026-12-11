// Ops.Array.Array1To3: old op version, not in the cables checkout. Op constructor body copied unchanged
// (minified) from the cables export in athrane/echospace; cables ops are MIT.
// conformance/lib/opbuilder.ts wraps it into a class op for the current runtime.
// id: 0d67fdf1-8e60-465e-9897-6aae6676e4c9
const e=this;const t={};const n=e.inArray("Array1x"),i=e.outArray("Array3x"),s=e.outNumber("Total points"),r=e.outNumber("Array length");var a=[];n.onChange=function(){var e=n.get();if(!e){i.set(null);s.set(0);r.set(0);return}if(e.length*3!=a.length){a.length=e.length*3}for(var t=0;t<e.length;t++){a[t*3+0]=t;a[t*3+1]=e[t];a[t*3+2]=0}i.set(null);i.set(a);s.set(a.length/3);r.set(a.length)}};
