import { build } from "esbuild";
import { mkdir, copyFile, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL(".", import.meta.url));
const dist = join(root, "dist");
await rm(dist, { recursive: true, force: true });
await mkdir(dist, { recursive: true });
await Promise.all(["index.html", "style.css"].map(name =>
  copyFile(join(root, "ui", name), join(dist, name))
));
await build({
  entryPoints: [join(root, "ui/editor/index.js")],
  outfile: join(dist, "editor.bundle.js"),
  bundle: true,
  platform: "browser",
  format: "iife",
  target: ["safari16", "chrome110", "firefox115"],
  minify: true,
  legalComments: "eof",
  logLevel: "info",
});

await build({
  entryPoints: [join(root, "ui/app.js")], outfile: join(dist, "app.js"),
  bundle: true, platform: "browser", format: "iife", jsx: "automatic",
  target: ["safari16", "chrome110", "firefox115"],
  define: {"process.env.NODE_ENV": '"production"'}, minify: true,
  legalComments: "eof", logLevel: "info",
});
