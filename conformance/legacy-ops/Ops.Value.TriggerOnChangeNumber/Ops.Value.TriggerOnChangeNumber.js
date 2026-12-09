// Ops.Value.TriggerOnChangeNumber as bundled in the public exports that use it (tob-har AYB-cables
// archiv/led-installation-control/js/patch.js), de-minified.
const inval = op.inFloat("Value");
const next = op.outTrigger("Next");
const number = op.outNumber("Number");

inval.onChange = function ()
{
    number.set(inval.get());
    next.trigger();
};
