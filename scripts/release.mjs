// Usage: pnpm release 0.2.0
// Sets the version everywhere, commits, tags v0.2.0 and pushes. GitHub Actions does the rest.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2]?.replace(/^v/, "");
if (!version || !/^\d+\.\d+\.\d+$/.test(version)) {
	console.error("Usage: pnpm release <major.minor.patch>");
	process.exit(1);
}
const git = (...args) => execFileSync("git", args, { stdio: "inherit" });
// Untracked files are fine: only the version files get committed.
if (execFileSync("git", ["status", "--porcelain", "--untracked-files=no"]).toString().trim()) {
	console.error("Commit or stash your changes first.");
	process.exit(1);
}

const setJson = (file) => {
	const json = JSON.parse(readFileSync(file, "utf8"));
	json.version = version;
	writeFileSync(file, JSON.stringify(json, null, 2) + "\n");
};
setJson("package.json");
setJson("src-tauri/tauri.conf.json");

const cargo = "src-tauri/Cargo.toml";
writeFileSync(cargo, readFileSync(cargo, "utf8").replace(/^version = ".*"$/m, `version = "${version}"`));
execFileSync("cargo", ["update", "--workspace", "--manifest-path", cargo], { stdio: "inherit" });

git("add", "package.json", "src-tauri/tauri.conf.json", cargo, "src-tauri/Cargo.lock");
git("commit", "-m", `Release v${version}`);
git("tag", `v${version}`);
git("push", "--atomic", "origin", "HEAD", `v${version}`);
console.log(`\nPushed v${version}. Watch the build: gh run watch`);
