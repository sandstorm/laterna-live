// Ops.String.StringNew2Old as bundled in the public exports that use it (chrsmlls333 cem-cablesgl-patches
// patches/tracer/js/ops.js), de-minified. No longer in cables.
const inStr = op.inString("String"),
    result = op.outValue("Result");

inStr.onChange = function ()
{
    const v = inStr.get();
    if (v !== 0) result.set(v);
};
