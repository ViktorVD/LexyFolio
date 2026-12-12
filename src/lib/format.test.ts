import { describe, expect, it } from "vitest";
import { parseAmount } from "./format";

describe("parseAmount", () => {
  it.each([
    ["10.000", 10000],
    ["1.250.000", 1250000],
    ["1.234,56", 1234.56],
    ["1234,56", 1234.56],
    ["0,5", 0.5],
    ["0.5", 0.5],
    ["1234.56", 1234.56],
    ["€ 2.500", 2500],
    ["", 0],
  ])("%s -> %d", (input, expected) => {
    expect(parseAmount(input)).toBeCloseTo(expected);
  });

  it.each(["abc", "1,2,3", "12a", "1..2"])("rejects %s", (input) => {
    expect(parseAmount(input)).toBeNaN();
  });
});
