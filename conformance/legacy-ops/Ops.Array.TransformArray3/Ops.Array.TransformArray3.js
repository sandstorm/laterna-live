// Ops.Array.TransformArray3 as bundled in the public exports that use it (cables-phonegap-skeleton
// www/js/patch.js), de-minified. Now Ops.Array.PointArray.TransformArray3 (which skips zero rotations
// and rejects lengths that are no multiple of 3).
const inExec = op.inTriggerButton("Transform"),
    inArr = op.inArray("Array"),
    transX = op.inValue("Translate X"),
    transY = op.inValue("Translate Y"),
    transZ = op.inValue("Translate Z"),
    scaleX = op.inValueSlider("Scale X", 1),
    scaleY = op.inValueSlider("Scale Y", 1),
    scaleZ = op.inValueSlider("Scale Z", 1),
    rotX = op.inValue("Rotation X"),
    rotY = op.inValue("Rotation Y"),
    rotZ = op.inValue("Rotation Z"),
    next = op.outTrigger("Next"),
    outArr = op.outArray("Result");

const resultArr = [];
let needsCalc = true;
const rotVec = vec3.create();
const emptyVec = vec3.create();

inExec.onTriggered = function ()
{
    const arr = inArr.get();
    if (!arr)
    {
        outArr.set(null);
        return;
    }
    if (needsCalc)
    {
        resultArr.length = arr.length;
        for (let i = 0; i < arr.length; i += 3)
        {
            resultArr[i + 0] = arr[i + 0] * scaleX.get();
            resultArr[i + 1] = arr[i + 1] * scaleY.get();
            resultArr[i + 2] = arr[i + 2] * scaleZ.get();
            resultArr[i + 0] = resultArr[i + 0] + transX.get();
            resultArr[i + 1] = resultArr[i + 1] + transY.get();
            resultArr[i + 2] = resultArr[i + 2] + transZ.get();
            vec3.set(rotVec, resultArr[i + 0], resultArr[i + 1], resultArr[i + 2]);
            vec3.rotateX(rotVec, rotVec, emptyVec, rotX.get() * CGL.DEG2RAD);
            vec3.rotateY(rotVec, rotVec, emptyVec, rotY.get() * CGL.DEG2RAD);
            vec3.rotateZ(rotVec, rotVec, emptyVec, rotZ.get() * CGL.DEG2RAD);
            resultArr[i + 0] = rotVec[0];
            resultArr[i + 1] = rotVec[1];
            resultArr[i + 2] = rotVec[2];
        }
        needsCalc = false;
        outArr.set(null);
        outArr.set(resultArr);
    }
    next.trigger();
};

inArr.onChange = transX.onChange = transY.onChange = transZ.onChange =
    scaleX.onChange = scaleY.onChange = scaleZ.onChange =
    rotX.onChange = rotY.onChange = rotZ.onChange = function () { needsCalc = true; };
