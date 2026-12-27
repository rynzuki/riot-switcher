import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "svelte-sonner";
import {
	ALREADY_SAVED,
	api,
	CLIENT_RUNNING,
	GAME_RUNNING,
	type Account,
	type Game,
	type LaunchEvent,
	type Snapshot,
	type Trashed,
} from "./api";
import { errorText } from "./format";
import { GAMES, gameInfo } from "./games";

/** Something that replaces the live session, so it may need the prompts first. */
export type Action = { kind: "switch"; puuid: string; game: Game | null } | { kind: "add"; reauth: Account | null };

interface Opts {
	/** undefined = not decided yet, ask if the signed-in account isn't saved. */
	saveCurrent?: boolean;
	/** The user agreed to close the running game (and the Riot Client with it). */
	force?: boolean;
	/** Adding only: the user agreed to close the open Riot Client. */
	closeClient?: boolean;
}

/**
 * What Riot reported after the steps: null while the steps still run, "waiting" until the
 * first `launch-status` event, then the last status heard.
 */
export type LaunchPhase = "waiting" | "signed-in" | "game-starting" | "wrong-account" | "timed-out" | null;

export interface SwitchRun {
	fromLabel: string | null;
	toLabel: string;
	game: Game | null;
	/** Already signed in as the target: only the launch step runs. */
	same: boolean;
	/** Backend step 0..3, 4 when finished. */
	step: number;
	launch: LaunchPhase;
	/** Riot confirmed the sign-in (and the game start, when `launch` is "game-starting"). */
	confirmed: boolean;
}

/**
 * How long the progress panel waits for Riot without hearing anything before it closes quietly.
 * A game usually reports within 21 s of the sign-in.
 */
const QUIET_MS = 25_000;
/** With no event this long after the steps, minimize anyway (Riot may not report at all). */
const MINIMIZE_FALLBACK_MS = 10_000;
const MINIMIZE_DELAY_MS = 1200;
const CLOSE_DELAY_MS = 1500;

/** A launch whose `launch-status` events are still listened to. Outlives the progress panel. */
interface Tracked {
	run: number;
	/** The progress panel this launch belongs to; it only closes its own. */
	panel: number;
	puuid: string;
	label: string;
	game: Game | null;
	signedIn: boolean;
	/** The success toast was shown. With a game it can still be waiting for the game's own result. */
	confirmed: boolean;
	/** Everything there is to say was said. */
	settled: boolean;
	/** The success toast, so a later result updates it instead of adding another. */
	toast?: string | number;
	minimized: boolean;
	quiet?: ReturnType<typeof setTimeout>;
	fallback?: ReturnType<typeof setTimeout>;
}

/** Copies text, falling back to a hidden textarea where the async clipboard is refused. */
async function copyText(text: string): Promise<boolean> {
	try {
		await navigator.clipboard.writeText(text);
		return true;
	} catch {
		const area = document.createElement("textarea");
		area.value = text;
		area.setAttribute("readonly", "");
		area.style.position = "fixed";
		area.style.opacity = "0";
		area.style.pointerEvents = "none";
		document.body.appendChild(area);
		area.select();
		try {
			return document.execCommand("copy");
		} catch {
			return false;
		} finally {
			area.remove();
		}
	}
}

class AppStore {
	snap = $state<Snapshot | null>(null);
	selectedId = $state<string | null>(null);
	game = $state<Game>("valorant");
	run = $state<SwitchRun | null>(null);

	unsavedPrompt = $state<{ action: Action; opts: Opts } | null>(null);
	gamePrompt = $state<{ action: Action; opts: Opts; games: string[] } | null>(null);
	/** Adding would close the open Riot Client (no game running). */
	clientPrompt = $state<{ action: Action; opts: Opts } | null>(null);
	/** `ready` is false while Riot is being closed and the session cleared. */
	adding = $state<{ id: number; reauth: Account | null; ready: boolean } | null>(null);
	private addId = 0;
	renaming = $state<Account | null>(null);
	removing = $state<Account | null>(null);
	settingsOpen = $state(false);
	/** A restore stopped because the account is saved again; `message` is the backend's sentence. */
	restoreConflict = $state<{ trashed: Trashed; message: string } | null>(null);
	/** A diagnostics report is being built. */
	reporting = $state(false);

	/** Sidebar filter text, matched against label and Riot ID. */
	filter = $state("");

	accounts = $derived(this.snap?.accounts ?? []);
	/** The accounts the sidebar shows, in order; keyboard navigation moves within these. */
	visibleAccounts = $derived.by(() => {
		const q = this.filter.trim().toLowerCase();
		if (!q) return this.accounts;
		return this.accounts.filter((a) => a.label.toLowerCase().includes(q) || a.riotId.toLowerCase().includes(q));
	});
	current = $derived(this.snap?.current ?? null);
	selected = $derived(this.accounts.find((a) => a.puuid === this.selectedId) ?? null);
	currentAccount = $derived(this.accounts.find((a) => a.puuid === this.current?.puuid) ?? null);
	busy = $derived(this.run !== null);

	/** The game certainly isn't on this PC. */
	isMissing(game: Game | null) {
		return game !== null && (this.snap?.notInstalled.includes(game) ?? false);
	}

	private launchListener: Promise<UnlistenFn> | null = null;
	/** Events that arrived while `switchAccount` hadn't returned its run id yet. */
	private buffered: LaunchEvent[] | null = null;
	private track: Tracked | null = null;
	/** The toast about a launch that didn't work out, dismissed when a new one starts. */
	private problemToast: string | number | null = null;
	private panel = 0;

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
		const launch = listen<LaunchEvent>("launch-status", (e) => this.onLaunch(e.payload));
		this.launchListener = launch;
		return () => {
			clearInterval(timer);
			unlisten.then((f) => f());
			launch.then((f) => f());
			this.launchListener = null;
			this.endTrack();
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
		// A filter that hides the account would leave it open but unlisted, and Enter inert.
		if (!this.visibleAccounts.some((a) => a.puuid === puuid)) this.filter = "";
		this.selectedId = puuid;
		const acc = this.accounts.find((a) => a.puuid === puuid);
		// A remembered game stays selected even when it's missing, so the page can say why it can't start.
		if (acc?.rememberGame && acc.game) this.game = acc.game;
		else if (this.isMissing(this.game)) this.game = GAMES.find((g) => !this.isMissing(g.id))?.id ?? this.game;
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

	/** Moves the account to Recently removed (with an Undo toast), or deletes it outright. */
	async remove(acc: Account, permanent = false) {
		if (!(await this.guard(api.remove(acc.puuid, permanent)))) return;
		if (permanent) {
			toast.success(`Deleted ${acc.label}`);
			return;
		}
		// The trash entry for this removal is the newest one for the account.
		const entry = (this.snap?.trash ?? [])
			.filter((t) => t.puuid === acc.puuid)
			.reduce<Trashed | null>((best, t) => (!best || t.removedAt > best.removedAt ? t : best), null);
		toast(`Removed ${acc.label}`, {
			description: "Kept in Recently removed for 7 days.",
			duration: 8000,
			action: entry ? { label: "Undo", onClick: () => this.restore(entry) } : undefined,
		});
	}

	/** Puts a removed account back. If it was saved again meanwhile, asks before replacing that copy. */
	async restore(t: Trashed, replace = false) {
		this.restoreConflict = null;
		try {
			const acc = await api.restore(t.id, replace);
			await this.refresh();
			this.select(acc.puuid);
			toast.success(`Restored ${acc.label}`);
		} catch (e) {
			const msg = errorText(e);
			if (!replace && msg.startsWith(ALREADY_SAVED)) {
				this.restoreConflict = { trashed: t, message: msg.slice(ALREADY_SAVED.length).trim() };
			} else {
				toast.error(msg);
			}
			await this.refresh();
		}
	}

	async deleteTrashed(t: Trashed) {
		if (await this.guard(api.deleteTrashed(t.id))) toast.success(`Deleted ${t.label}`);
	}

	async dismissInterrupted() {
		await this.guard(api.dismissInterrupted());
	}

	/** Builds the diagnostics report and puts it on the clipboard. Nothing is uploaded. */
	async copyReport() {
		if (this.reporting) return;
		this.reporting = true;
		try {
			const text = await api.report();
			if (await copyText(text)) toast.success("Report copied. Nothing was sent anywhere.");
			else toast.error("Couldn't copy the report to the clipboard.");
		} catch (e) {
			toast.error(errorText(e));
		} finally {
			this.reporting = false;
		}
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
		this.clientPrompt = null;
		const cur = this.current;
		const target = action.kind === "switch" ? action.puuid : null;
		const unsaved = cur && cur.puuid !== target && !this.accounts.some((a) => a.puuid === cur.puuid);
		if (opts.saveCurrent === undefined && unsaved) {
			this.unsavedPrompt = { action, opts };
			return;
		}
		const o = { saveCurrent: opts.saveCurrent ?? false, force: opts.force ?? false, closeClient: opts.closeClient ?? false };
		// Adding closes Riot: ask first without flashing the add dialog. The
		// backend checks again, so a stale snapshot can't skip the question.
		if (action.kind === "add" && !o.force) {
			// The snapshot can be up to a few seconds old; a client opened just now should still be asked about.
			await this.refresh();
			const games = this.snap?.runningGames ?? [];
			if (games.length) {
				this.gamePrompt = { action, opts: o, games };
				return;
			}
			if (!o.closeClient && this.snap?.clientOpen) {
				this.clientPrompt = { action, opts: o };
				return;
			}
		}
		// Open the dialog straight away; closing Riot can take several seconds.
		const id = ++this.addId;
		const stillOpen = () => this.adding?.id === id;
		try {
			if (action.kind === "switch") {
				await this.doSwitch(action, o);
				// A finished switch settles whatever an interrupted one left behind.
				if (this.snap?.interrupted) await api.dismissInterrupted().catch(console.error);
			} else {
				this.adding = { id, reauth: action.reauth, ready: false };
				// Adding stops the tracked launch in the backend; stop its timers too.
				this.endTrack();
				this.dismissProblem();
				await api.beginAdd(o.saveCurrent, o.force, o.closeClient);
				// Unless the user cancelled while waiting.
				if (stillOpen()) this.adding = { id, reauth: action.reauth, ready: true };
			}
		} catch (e) {
			if (stillOpen()) this.adding = null;
			const msg = errorText(e);
			if (msg.startsWith(GAME_RUNNING)) {
				this.gamePrompt = { action, opts: o, games: msg.slice(GAME_RUNNING.length).split("|") };
			} else if (msg.startsWith(CLIENT_RUNNING)) {
				this.clientPrompt = { action, opts: o };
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
		const panel = ++this.panel;
		this.endTrack();
		this.dismissProblem();
		this.run = {
			fromLabel: this.currentAccount?.label ?? this.current?.riotId ?? null,
			toLabel: target.label,
			game: a.game,
			same,
			step: same ? 3 : -1,
			launch: null,
			confirmed: false,
		};
		const unlisten = await listen<number>("switch-progress", (e) => {
			if (this.run && this.panel === panel) this.run.step = e.payload;
		});
		// Events can arrive before the run id does: hold them until switchAccount returns.
		await this.launchListener;
		this.buffered = [];
		try {
			const run = await api.switchAccount(a.puuid, a.game, o.saveCurrent, o.force);
			const early = this.buffered ?? [];
			this.buffered = null;
			if (this.run && this.panel === panel) {
				this.run.step = 4;
				this.run.launch = "waiting";
			}
			const t: Tracked = {
				run,
				panel,
				puuid: a.puuid,
				label: target.label,
				game: a.game,
				signedIn: false,
				confirmed: false,
				settled: false,
				minimized: false,
			};
			this.track = t;
			t.quiet = setTimeout(() => this.quietClose(t), QUIET_MS);
			t.fallback = setTimeout(() => this.minimize(t), MINIMIZE_FALLBACK_MS);
			for (const e of early) if (e.run === run && this.track === t) this.onLaunchFor(t, e);
		} catch (e) {
			this.buffered = null;
			if (this.panel === panel) this.run = null;
			throw e;
		} finally {
			unlisten();
		}
	}

	private onLaunch(e: LaunchEvent) {
		if (this.buffered) this.buffered.push(e);
		else if (this.track?.run === e.run) this.onLaunchFor(this.track, e);
	}

	private onLaunchFor(t: Tracked, e: LaunchEvent) {
		clearTimeout(t.fallback);
		// Hearing from Riot restarts the quiet timer, unless the launch is already confirmed.
		if (!t.confirmed) {
			clearTimeout(t.quiet);
			t.quiet = setTimeout(() => this.quietClose(t), QUIET_MS);
		}
		switch (e.status) {
			case "signed-in":
				t.signedIn = true;
				if (this.ownsPanel(t) && !t.confirmed) this.run!.launch = "signed-in";
				// Without a game there's nothing more to wait for.
				if (!t.game) this.succeed(t, "signed-in");
				break;
			case "game-starting":
				this.succeed(t, "game-starting");
				break;
			case "wrong-account":
				this.endTrack(t);
				this.closePanel(t);
				this.wrongAccount(t, e.actualPuuid);
				break;
			case "timed-out": {
				this.endTrack(t);
				this.closePanel(t);
				if (t.settled) break;
				const name = gameInfo(t.game)?.name ?? "the game";
				if (t.signedIn) {
					this.problem(t, `Signed in as ${t.label}, but ${name} didn't report starting`, {
						description: `Start ${name} from the Riot Client.`,
					});
				} else {
					this.problem(t, `Couldn't confirm ${t.label} signed in within 2 minutes. Check the Riot Client.`);
				}
				break;
			}
			case "needs-update":
			case "needs-player": {
				this.endTrack(t);
				this.closePanel(t);
				const name = gameInfo(t.game)?.name ?? "The game";
				const update = e.status === "needs-update";
				this.problem(t, update ? `${name} needs an update` : `${name} needs something from you first`, {
					description: `Signed in as ${t.label}. ${update ? "Update and start it in the Riot Client." : "Open the Riot Client to continue."}`,
				});
				break;
			}
			case "launch-refused": {
				this.endTrack(t);
				this.closePanel(t);
				const name = gameInfo(t.game)?.name ?? "the game";
				this.problem(t, `The Riot Client didn't start ${name}`, {
					description: `It refused the launch request${e.httpStatus ? ` (HTTP ${e.httpStatus})` : ""}. Start ${name} from the Riot Client.`,
				});
				break;
			}
		}
	}

	/** Riot confirmed the launch: show it, minimize if wanted, and close the panel shortly after. */
	private succeed(t: Tracked, status: "signed-in" | "game-starting") {
		// The game can report after the sign-in was already shown on its own.
		const late = t.confirmed;
		if (t.settled || (late && status === "signed-in")) return;
		t.confirmed = true;
		t.settled = status === "game-starting" || !t.game;
		clearTimeout(t.quiet);
		clearTimeout(t.fallback);
		if (this.ownsPanel(t)) {
			this.run!.launch = status;
			this.run!.confirmed = true;
		}
		const game = gameInfo(t.game);
		// Only "game-starting" means Riot said the game is on its way.
		const description = !game
			? "The Riot Client is open."
			: status === "game-starting"
				? `${game.name} is starting.`
				: `Waiting for ${game.name} to start.`;
		t.toast = toast.success(`Signed in as ${t.label}`, { id: t.toast, description });
		if (late) return;
		setTimeout(() => this.minimize(t), MINIMIZE_DELAY_MS);
		setTimeout(() => this.closePanel(t), CLOSE_DELAY_MS);
	}

	/** Nothing heard for a while: close the panel without claiming anything Riot didn't say. */
	private quietClose(t: Tracked) {
		if (t.confirmed) return;
		// Signed in but the game hasn't reported yet: the sign-in itself is confirmed.
		if (t.signedIn) this.succeed(t, "signed-in");
		else this.closePanel(t);
	}

	/**
	 * Says what went wrong with a launch. These can arrive minutes later, when the window is
	 * already minimized; then the message stays until it's closed or another launch starts.
	 */
	private problem(t: Tracked, title: string, options: { description?: string; action?: { label: string; onClick: () => void } } = {}) {
		this.dismissProblem();
		this.problemToast = toast.warning(title, {
			...options,
			duration: t.minimized ? Infinity : 10_000,
			closeButton: t.minimized,
		});
	}

	private async wrongAccount(t: Tracked, actual: string | null) {
		await this.refresh();
		const cur = this.current;
		const saved = actual ? this.accounts.find((a) => a.puuid === actual) : undefined;
		// Riot's answer and the session file agree on who signed in.
		const matchesFile = actual !== null && cur?.puuid === actual;
		const name =
			saved?.label ??
			(matchesFile || actual === null ? (this.currentAccount?.label ?? cur?.riotId) : undefined) ??
			"another account";
		this.problem(t, `Riot signed in as ${name}`, {
			description: `Not ${t.label}. The Riot Client used a different session than the one Switcher saved.`,
			action:
				matchesFile && !saved
					? {
							label: "Save as new account",
							onClick: async () => {
								const acc = await this.saveCurrent();
								if (acc) toast.success(`Saved ${acc.label}`);
							},
						}
					: undefined,
		});
	}

	private dismissProblem() {
		if (this.problemToast !== null) toast.dismiss(this.problemToast);
		this.problemToast = null;
	}

	private ownsPanel(t: Tracked) {
		return this.run !== null && this.panel === t.panel;
	}

	private closePanel(t: Tracked) {
		if (this.ownsPanel(t)) this.run = null;
	}

	private minimize(t: Tracked) {
		// A launch that went wrong (or was replaced by a newer one) keeps the window up.
		if (t.minimized || this.track !== t || this.snap?.settings.keepOpen) return;
		t.minimized = true;
		getCurrentWindow().minimize();
	}

	/** Stops listening for a launch (the given one, or whichever is tracked). */
	private endTrack(t: Tracked | null = this.track) {
		if (!t) return;
		clearTimeout(t.quiet);
		clearTimeout(t.fallback);
		if (this.track === t) this.track = null;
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
