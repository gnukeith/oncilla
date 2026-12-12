// Compile a default-exported expression without running any plugin code during packaging.
export function compile(source: string): string {
  const js = new Bun.Transpiler({ loader: "ts" }).transformSync(source).trim();
  if (!js.startsWith("export default ")) throw new Error("Expected one default export");
  return js.slice("export default ".length).replace(/;$/, "");
}

if (import.meta.main) {
  await Bun.write("plugins/starter.js", compile(await Bun.file("plugins/starter.ts").text()));
}
