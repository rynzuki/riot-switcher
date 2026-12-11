import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { toast } from "svelte-sonner";
import { errorText } from "./format";

/** Checks GitHub Releases for a newer signed build and installs it on request. */
class Updater {
	version = $state("");
	update = $state<Update | null>(null);
	checking = $state(false);
	/** 0..1 while downloading, null otherwise. */
	progress = $state<number | null>(null);

	async init() {
		this.version = await getVersion();
		await this.check(true);
	}

	async check(silent = false) {
		if (this.checking || this.progress !== null) return;
		this.checking = true;
		try {
			const found = await check();
			this.update = found;
			if (found) {
				toast.info(`Switcher ${found.version} is available`, {
					description: `You have ${this.version}. Installing takes a few seconds and restarts Switcher.`,
					duration: Infinity,
					action: { label: "Update", onClick: () => this.install() },
				});
			} else if (!silent) {
				toast.success("Switcher is up to date", { description: `Version ${this.version}` });
			}
		} catch (e) {
			if (!silent) toast.error("Couldn't check for updates", { description: errorText(e) });
			else console.warn("update check failed", e);
		} finally {
			this.checking = false;
		}
	}

	async install() {
		const u = this.update;
		if (!u || this.progress !== null) return;
		let total = 0;
		let done = 0;
		this.progress = 0;
		const id = toast.loading(`Downloading Switcher ${u.version}…`);
		try {
			await u.downloadAndInstall((e) => {
				if (e.event === "Started") total = e.data.contentLength ?? 0;
				else if (e.event === "Progress") {
					done += e.data.chunkLength;
					if (total) this.progress = done / total;
				}
			});
			// On Windows the installer closes the app itself; this covers the other cases.
			await relaunch();
		} catch (e) {
			this.progress = null;
			toast.error("Update failed", { id, description: errorText(e) });
		}
	}
}

export const updater = new Updater();
