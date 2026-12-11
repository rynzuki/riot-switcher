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
	checkedAt = $state<number | null>(null);
	/** The "what's new" dialog. */
	open = $state(false);
	/** Downloaded / total bytes while installing, null otherwise. */
	progress = $state<{ done: number; total: number } | null>(null);

	/** Bullet points from the release notes ("- item" lines), or the plain text as one item. */
	notes = $derived.by(() => {
		const body = this.update?.body?.trim();
		if (!body) return [];
		const bullets = body
			.split(/\r?\n/)
			.map((l) => l.match(/^\s*[-*]\s+(.*)$/)?.[1]?.trim())
			.filter((l): l is string => !!l);
		return bullets.length ? bullets : [body];
	});

	async init() {
		this.version = await getVersion();
		await this.check(true);
	}

	/** silent: on start, only the sidebar card shows a found update and errors are only logged. */
	async check(silent = false) {
		if (this.checking || this.progress) return;
		this.checking = true;
		try {
			const found = await check();
			this.update = found;
			this.checkedAt = Date.now();
			if (found && !silent) this.open = true;
		} catch (e) {
			if (!silent) toast.error("Couldn't check for updates", { description: errorText(e) });
			else console.warn("update check failed", e);
		} finally {
			this.checking = false;
		}
	}

	async install() {
		const u = this.update;
		if (!u || this.progress) return;
		this.open = true;
		this.progress = { done: 0, total: 0 };
		try {
			await u.downloadAndInstall((e) => {
				if (!this.progress) return;
				if (e.event === "Started") this.progress.total = e.data.contentLength ?? 0;
				else if (e.event === "Progress") this.progress.done += e.data.chunkLength;
				else this.progress.done = this.progress.total;
			});
			// On Windows the installer closes the app itself; this covers the other cases.
			await relaunch();
		} catch (e) {
			this.progress = null;
			toast.error("Update failed", { description: errorText(e) });
		}
	}
}

export const updater = new Updater();
