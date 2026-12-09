// Ops.Array.ArrayMath as bundled in the public exports that use it (memory-traces-app
// js/patch.js), de-minified. Replaced by Ops.Array.Math.ArrayMath in cables since.
const inArray = op.inArray("array 0"),
    inNumber = op.inValueFloat("Number for math", 0),
    mathSelect = op.inSwitch("Math function", ["+", "-", "*", "/", "%", "min", "max"], "+"),
    outArray = op.outArray("Array result"),
    outArrayLength = op.outNumber("Array length");

op.toWorkPortsNeedToBeLinked(inArray);

let mathFunc;
const mathArray = [];

inArray.onChange = inNumber.onChange = update;
mathSelect.onChange = onFilterChange;
onFilterChange();

inArray.onLinkChanged = () =>
{
    if (inArray) inArray.copyLinkedUiAttrib("stride", outArray);
};

function onFilterChange()
{
    const m = mathSelect.get();
    if (m === "+") mathFunc = function (a, b) { return a + b; };
    else if (m === "-") mathFunc = function (a, b) { return a - b; };
    else if (m === "*") mathFunc = function (a, b) { return a * b; };
    else if (m === "/") mathFunc = function (a, b) { return a / b; };
    else if (m === "%") mathFunc = function (a, b) { return a % b; };
    else if (m === "min") mathFunc = function (a, b) { return Math.min(a, b); };
    else if (m === "max") mathFunc = function (a, b) { return Math.max(a, b); };
    update();
    op.setUiAttrib({ "extendTitle": m });
}

function update()
{
    const arr = inArray.get();
    mathArray.length = 0;
    if (!arr)
    {
        outArrayLength.set(0);
        outArray.set(null);
        return;
    }
    const num = inNumber.get();
    mathArray.length = arr.length;
    for (let i = 0; i < arr.length; i++) mathArray[i] = mathFunc(arr[i], num);
    outArray.setRef(mathArray);
    outArrayLength.set(mathArray.length);
}
