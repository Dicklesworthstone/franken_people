// Compile MPFB2 CC0 material masks into scalar vertex attributes. No body
// texture or texture coordinates are emitted. Use the map from build_features.
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";

const [root, mapPath, output] = process.argv.slice(2);
if (!output) throw new Error("Expected MPFB2 data folder, vertex index JSON and output");
const base = readFileSync(path.join(root, "3dobjs", "base.obj"), "utf8");
const map = JSON.parse(readFileSync(mapPath, "utf8"));
if (map.length !== 13718 || !base.includes("CC0")) throw new Error("Unexpected mesh");
const uv = [], corners = new Map();
for (const line of base.split("\n")) {
    if (line === "g body") continue;
    if (/^g /.test(line)) break;
    if (line.startsWith("vt ")) {
        const [, u, v] = line.trim().split(/\s+/).map(Number);
        uv.push([u, 1 - v]);
    }
    if (line.startsWith("f ")) {
        for (const token of line.trim().split(/\s+/).slice(1)) {
            const [v, t] = token.split("/").map(Number);
            if (!corners.has(v - 1)) corners.set(v - 1, new Set());
            corners.get(v - 1).add(t - 1);
        }
    }
}
if (corners.size < 13000) throw new Error("Unexpected body group");
const attrs = ["lips", "inside-mouth", "eyelids", "ears", "fingernails", "face"];
const data = Buffer.alloc(map.length * attrs.length);
for (const [channel, attribute] of attrs.entries()) {
    const name = path.join(root, "textures", "mpfb_" + attribute + ".jpg");
    const values = execFileSync("ffmpeg", ["-v", "error", "-i", name, "-pix_fmt", "gray",
        "-f", "rawvideo", "-"], {maxBuffer: 8 << 20});
    const n = 2048;
    if (values.length !== n*n) throw new Error("Unexpected resolution");
    const index = p => Math.max(0, Math.min(n - 1, Math.floor(n * p)));
    let count = 0;
    for (const [i, v] of map.entries()) {
        let mask = 0;
        for (const t of corners.get(v) ?? []) {
            const [u, w] = uv[t];
            mask = Math.max(mask, values[index(w) * n + index(u)]);
        }
        data[i*attrs.length+channel] = mask;
        if (mask >= 128) count++;
    }
    if (!count || count > map.length / 2) throw new Error("Unexpected mask");
    console.log(attribute, count);
}
writeFileSync(output, data, { flag: "wx" });
console.log(data.length, createHash("sha256").update(data).digest("hex"));
