// Ops.Array.ArrayMathArray as bundled in the public exports that use it (cables-phonegap-skeleton
// www/js/patch.js), de-minified. Renamed to Ops.Array.Math.ArrayMathArray in cables since.
const inArray_0 = op.inArray("array 0"),
    inArray_1 = op.inArray("array 1"),
    mathSelect = op.inSwitch("Math function", ["+", "-", "*", "/", "%", "min", "max"], "+"),
    outArray = op.outArray("Array result"),
    outArrayLength = op.outNumber("Array length");

let showingError = false;
const mathArray = [];
let selectIndex = 0;

op.toWorkPortsNeedToBeLinked(inArray_1, inArray_0);

const MATH_FUNC_ADD = 0, MATH_FUNC_SUB = 1, MATH_FUNC_MUL = 2, MATH_FUNC_DIV = 3, MATH_FUNC_MOD = 4, MATH_FUNC_MIN = 5, MATH_FUNC_MAX = 6;

function update()
{
    const array0 = inArray_0.get(), array1 = inArray_1.get();
    mathArray.length = 0;
    if (array0 && array1)
    {
        if (array0.length === array1.length)
        {
            if (showingError)
            {
                showingError = false;
                op.uiAttr({ "error": null });
            }
            mathArray.length = array0.length;
            let i = 0;
            if (selectIndex === MATH_FUNC_ADD) for (i = 0; i < array0.length; i++) mathArray[i] = array0[i] + array1[i];
            else if (selectIndex === MATH_FUNC_SUB) for (i = 0; i < array0.length; i++) mathArray[i] = array0[i] - array1[i];
            else if (selectIndex === MATH_FUNC_MUL) for (i = 0; i < array0.length; i++) mathArray[i] = array0[i] * array1[i];
            else if (selectIndex === MATH_FUNC_DIV) for (i = 0; i < array0.length; i++) mathArray[i] = array0[i] / array1[i];
            else if (selectIndex === MATH_FUNC_MOD) for (i = 0; i < array0.length; i++) mathArray[i] = array0[i] % array1[i];
            else if (selectIndex === MATH_FUNC_MIN) for (i = 0; i < array0.length; i++) mathArray[i] = Math.min(array0[i], array1[i]);
            else if (selectIndex === MATH_FUNC_MAX) for (i = 0; i < array0.length; i++) mathArray[i] = Math.max(array0[i], array1[i]);
            outArray.set(null);
            outArrayLength.set(mathArray.length);
            outArray.set(mathArray);
        }
        else if (!showingError)
        {
            op.uiAttr({ "error": "Arrays do not have the same length !" });
            showingError = true;
        }
    }
    else outArrayLength.set(0);
}

mathSelect.onChange = function ()
{
    const v = mathSelect.get();
    if (v === "+") selectIndex = MATH_FUNC_ADD;
    else if (v === "-") selectIndex = MATH_FUNC_SUB;
    else if (v === "*") selectIndex = MATH_FUNC_MUL;
    else if (v === "/") selectIndex = MATH_FUNC_DIV;
    else if (v === "%") selectIndex = MATH_FUNC_MOD;
    else if (v === "min") selectIndex = MATH_FUNC_MIN;
    else if (v === "max") selectIndex = MATH_FUNC_MAX;
    update();
    op.setUiAttrib({ "extendTitle": v });
};
inArray_0.onChange = update;
inArray_1.onChange = update;
update();
