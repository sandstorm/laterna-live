// Ops.String.SwitchStringBoolean as bundled in the public exports that use it (chrsmlls333 cem-cablesgl-patches
// patches/tracer/js/ops.js), de-minified. No longer in cables.
const inBool = op.inValueBool("Boolean"),
    strTrue = op.inString("True", "Yes"),
    strFalse = op.inString("False", "No"),
    result = op.outString("Result");

function update()
{
    if (inBool.get()) result.set(strTrue.get());
    else result.set(strFalse.get());
}

inBool.onChange = strFalse.onChange = strTrue.onChange = update;
update();
