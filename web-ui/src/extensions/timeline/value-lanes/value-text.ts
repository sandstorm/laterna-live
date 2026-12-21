import type { Param, ParamValue } from "../../../generated/index.ts";
import { INTENSITY } from "../../../core/params/params.ts";
import { formatValue, percent, toHex } from "../../../core/values/values.ts";

/** A value in words, as its control says it. */
export function textOf(param: Param, value: ParamValue): string {
  switch (param.kind) {
    case "float":
      return param.name === INTENSITY ? percent(Number(value)) : formatValue(Number(value));
    case "color":
      return toHex(value as number[]);
    case "bool":
      return value ? "on" : "off";
    case "choice":
      return param.labels[param.values.indexOf(Number(value))] ?? String(value);
    case "point":
      return (value as number[]).map(formatValue).join(", ");
    default:
      return String(value).split("/").at(-1)!;
  }
}
