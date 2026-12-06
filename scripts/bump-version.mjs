// เปลี่ยนเวอร์ชันพร้อมกันทุกไฟล์: node scripts/bump-version.mjs 1.3.0
// (package.json, src-tauri/tauri.conf.json, src-tauri/Cargo.toml และ Cargo.lock)
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2]?.replace(/^v/, "");
if (!version || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error("ใช้: node scripts/bump-version.mjs <เวอร์ชัน เช่น 1.3.0>");
  process.exit(1);
}

function edit(path, fn) {
  const before = readFileSync(path, "utf8");
  const after = fn(before);
  if (after === before) throw new Error(`ไม่พบเวอร์ชันที่จะแก้ใน ${path}`);
  writeFileSync(path, after);
  console.log(`แก้ ${path}`);
}

for (const path of ["package.json", "src-tauri/tauri.conf.json"]) {
  edit(path, (t) => t.replace(/("version":\s*")[^"]+(")/, `$1${version}$2`));
}
edit("src-tauri/Cargo.toml", (t) => t.replace(/^version = "[^"]+"/m, `version = "${version}"`));
edit("src-tauri/Cargo.lock", (t) =>
  t.replace(/(\[\[package\]\]\nname = "star-mc"\nversion = ")[^"]+(")/, `$1${version}$2`),
);

console.log(`\nเสร็จแล้ว ต่อไป:\n  git commit -am "Release ${version}"\n  git tag v${version}\n  git push && git push origin v${version}`);
