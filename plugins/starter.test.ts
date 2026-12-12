import { expect, test } from "bun:test";
import { compile } from "./build.ts";
import suggestions from "./starter.ts";

test("the packaged starter matches its TypeScript source", async () => {
  const js = compile(await Bun.file("plugins/starter.ts").text());
  expect(js).toEqual(await Bun.file("plugins/starter.js").text());
  expect(js).toContain(suggestions[0]?.label ?? "missing suggestion");
});

test("packaging rejects top-level statements", () => {
  expect(() => compile('throw new Error("test"); export default [];')).toThrow("Expected one default export");
});
