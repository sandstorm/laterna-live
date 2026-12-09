// Ops.Array.ParseArray_v2 as bundled in the public exports that use it (cables-embedding
// example_vars_preinit/js/patch.js), de-minified. No longer in cables (see StringToArray_v2).
const text = op.inStringEditor("text", "1,2,3"),
    separator = op.inString("separator", ","),
    toNumber = op.inValueBool("Numbers", true),
    parsed = op.outTrigger("Parsed"),
    arr = op.outArray("array"),
    len = op.outValue("length");

function parse()
{
    if (!text.get())
    {
        arr.set(null);
        arr.set([]);
        len.set(0);
        return;
    }
    const r = text.get().split(separator.get());
    if (r[r.length - 1] === "") r.length -= 1;
    len.set(r.length);
    op.setUiError("notnum", null);
    if (toNumber.get())
    {
        let hasStrings = false;
        for (let i = 0; i < r.length; i++)
        {
            r[i] = Number(r[i]);
            if (!CABLES.isNumeric(r[i])) hasStrings = true;
        }
        if (hasStrings) op.setUiError("notnum", "Parse Error / Not all values numerical!");
    }
    arr.set(null);
    arr.set(r);
    parsed.trigger();
}

text.onChange = separator.onChange = toNumber.onChange = parse;
parse();
