import type { LucentErrorShape } from "../types";

export function asLucentError(e: unknown): LucentErrorShape {
  if (e && typeof e === "object" && "kind" in e && "message" in e) {
    return e as LucentErrorShape;
  }
  return { kind: "io", message: e instanceof Error ? e.message : String(e) };
}
export const errKind = (e: unknown): string => asLucentError(e).kind;
export const errMessage = (e: unknown): string => asLucentError(e).message;
