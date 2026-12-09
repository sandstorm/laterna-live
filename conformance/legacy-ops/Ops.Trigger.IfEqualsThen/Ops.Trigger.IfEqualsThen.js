// Ops.Trigger.IfEqualsThen as bundled in the public exports that use it (chrsmlls333 cem-cablesgl-patches
// patches/tracer/js/ops.js), de-minified.
const exe = op.inTrigger("exe");
const value1 = op.inValue("Value 1", 0);
const value2 = op.inValue("Value 2", 0);
const triggerThen = op.addOutPort(new CABLES.Port(op, "then", CABLES.OP_PORT_TYPE_FUNCTION));
const triggerElse = op.addOutPort(new CABLES.Port(op, "else", CABLES.OP_PORT_TYPE_FUNCTION));

function exec()
{
    if (value1.get() == value2.get()) triggerThen.trigger();
    else triggerElse.trigger();
}

exe.onTriggered = exec;
