import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "svelte-sonner";
import { api, GAME_RUNNING, type Account, type Game, type Snapshot } from "./api";
import { errorText } from "./format";
import { gameInfo } from "./games";

/** Something that replaces the live session, so it may need the prompts first. */
export type Action = { kind: "switch"; puuid: string; game: Game | null } | { kind: "add"; reauth: Account | null };

interface Opts {
	/** undefined = not decided yet, ask if the signed-in account isn't saved. */
	saveCurrent?: boolean;
	force?: boolean;
}

export interface SwitchRun {
	fromLabel: string | null;
	toLabel: string;
	game: Game | null;
	/** Already signed in as the target: only the launch step runs. */
	same: boolean;
	/** Backend step 0..3, 4 when finished. */
	step: number;
}

class AppStore {
	snap = $state<Snapshot | null>(null);
	selectedId = $state<string | null>(null);
	game = $state<Game>("valorant");
	run = $state<SwitchRun | null>(null);

	unsavedPrompt = $state<{ action: Action; opts: Opts } | null>(null);
	gamePrompt = $state<{ action: Action; opts: Opts; game: string } | null>(null);
	/** `ready` is false while Riot is being closed and the session cleared. */
	adding = $state<{ id: number; reauth: Account | null; ready: boolean } | null>(null);
	private addId = 0;
	renaming = $state<Account | null>(null);
	removing = $state<Account | null>(null);
	settingsOpen = $state(false);

	accounts = $derived(this.snap?.accounts ?? []);
	current = $derived(this.snap?.current ?? null);
	selected = $derived(this.accounts.find((a) => a.puuid === this.selectedId) ?? null);
	currentAccount = $derived(this.accounts.find((a) => a.puuid === this.current?.puuid) ?? null);
	busy = $derived(this.run !== null);

	init() {
		// The window starts hidden; show it once the first real frame is painted
		// so it never appears as a blank rectangle.
		this.refresh().finally(() =>
			requestAnimationFrame(() =>
				requestAnimationFrame(() => {
					const win = getCurrentWindow();
					win.show().then(() => win.setFocus());
				}),
			),
		);
		const timer = setInterval(() => this.refresh(), 3000);
		const unlisten = listen<string>("account-expired", async (e) => {
			await this.refresh();
			const acc = this.accounts.find((a) => a.puuid === e.payload);
			toast.warning(`Riot signed ${acc?.label ?? "an account"} out`, {
				description: "Sign in to it once more to refresh its saved session.",
			});
		});
		return () => {
			clearInterval(timer);
			unlisten.then((f) => f());
		};
	}

	async refresh() {
		try {
			const s = await api.state();
			this.snap = s;
			if (!s.accounts.some((a) => a.puuid === this.selectedId)) {
				const pick = s.accounts.find((a) => a.puuid === s.current?.puuid) ?? s.accounts[0];
				this.selectedId = null;
				if (pick) this.select(pick.puuid);
			}
		} catch (e) {
			console.error(e);
		}
	}

	select(puuid: string) {
		this.selectedId = puuid;
		const acc = this.accounts.find((a) => a.puuid === puuid);
		if (acc?.rememberGame && acc.game) this.game = acc.game;
	}

	async pickGame(game: Game) {
		this.game = game;
		const acc = this.selected;
		if (acc?.rememberGame) await this.guard(api.setGame(acc.puuid, game, true));
	}

	async setRemember(on: boolean) {
		const acc = this.selected;
		if (acc) await this.guard(api.setGame(acc.puuid, on ? this.game : null, on));
	}

	async setKeepOpen(keepOpen: boolean) {
		await this.guard(api.setSettings({ keepOpen }));
	}

	async rename(acc: Account, label: string) {
		await this.guard(api.rename(acc.puuid, label));
	}

	async remove(acc: Account) {
		if (await this.guard(api.remove(acc.puuid))) toast.success(`Removed ${acc.label}`);
	}

	async saveCurrent(label: string | null = null) {
		try {
			const acc = await api.saveCurrent(label);
			await this.refresh();
			if (acc) this.select(acc.puuid);
			return acc;
		} catch (e) {
			toast.error(errorText(e));
			return null;
		}
	}

	/** Runs a session-replacing action, stopping for the unsaved-account and running-game prompts. */
	async perform(action: Action, opts: Opts = {}) {
		this.unsavedPrompt = null;
		this.gamePrompt = null;
		const cur = this.current;
		const target = action.kind === "switch" ? action.puuid : null;
		const unsaved = cur && cur.puuid !== target && !this.accounts.some((a) => a.puuid === cur.puuid);
		if (opts.saveCurrent === undefined && unsaved) {
			this.unsavedPrompt = { action, opts };
			return;
		}
		const o = { saveCurrent: opts.saveCurrent ?? false, force: opts.force ?? false };
		// Open the dialog straight away; closing Riot can take several seconds.
		const id = ++this.addId;
		const stillOpen = () => this.adding?.id === id;
		try {
			if (action.kind === "switch") {
				await this.doSwitch(action, o);
			} else {
				this.adding = { id, reauth: action.reauth, ready: false };
				await api.beginAdd(o.saveCurrent, o.force);
				// Unless the user cancelled while waiting.
				if (stillOpen()) this.adding = { id, reauth: action.reauth, ready: true };
			}
		} catch (e) {
			if (stillOpen()) this.adding = null;
			const msg = errorText(e);
			if (msg.startsWith(GAME_RUNNING)) {
				this.gamePrompt = { action, opts: o, game: msg.slice(GAME_RUNNING.length) };
			} else {
				toast.error(msg);
			}
		} finally {
			await this.refresh();
		}
	}

	private async doSwitch(a: Extract<Action, { kind: "switch" }>, o: Required<Opts>) {
		const target = this.accounts.find((x) => x.puuid === a.puuid);
		if (!target) throw "That account isn't saved anymore.";
		const same = this.current?.puuid === a.puuid;
		this.run = {
			fromLabel: this.currentAccount?.label ?? this.current?.riotId ?? null,
			toLabel: target.label,
			game: a.game,
			same,
			step: same ? 3 : -1,
		};
		const unlisten = await listen<number>("switch-progress", (e) => {
			if (this.run) this.run.step = e.payload;
		});
		try {
			await api.switchAccount(a.puuid, a.game, o.saveCurrent, o.force);
			if (this.run) this.run.step = 4;
			const game = gameInfo(a.game);
			toast.success(same ? `Starting ${game?.name ?? "the Riot Client"}` : `Signed in as ${target.label}`, {
				description: game ? `${game.name} is starting…` : "The Riot Client is opening…",
			});
			if (!this.snap?.settings.keepOpen) setTimeout(() => getCurrentWindow().minimize(), 1200);
			setTimeout(() => (this.run = null), 1500);
		} catch (e) {
			this.run = null;
			throw e;
		} finally {
			unlisten();
		}
	}

	private async guard(p: Promise<unknown>) {
		try {
			await p;
			return true;
		} catch (e) {
			toast.error(errorText(e));
			return false;
		} finally {
			await this.refresh();
		}
	}
}

export const app = new AppStore();
