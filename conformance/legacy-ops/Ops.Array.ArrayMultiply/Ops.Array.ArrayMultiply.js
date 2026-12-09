// Ops.Array.ArrayMultiply as bundled in the public exports that use it (cables-phonegap-skeleton
// www/js/patch.js), de-minified. Renamed to Ops.Array.Math.ArrayMultiply in cables since.
const inArray = op.inArray("In"),
    inValue = op.inValue("Value", 1),
    outArray = op.outArray("Result");

const newArr = [];
outArray.set(newArr);

inArray.onChange = inValue.onChange = function ()
{
    const arr = inArray.get();
    if (arr)
    {
        const mul = inValue.get();
        if (newArr.length != arr.length) newArr.length = arr.length;
        for (let i = 0; i < arr.length; i++) newArr[i] = arr[i] * mul;
        outArray.set(null);
        outArray.set(newArr);
    }
};
