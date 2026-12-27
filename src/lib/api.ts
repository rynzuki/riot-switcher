import { invoke } from "@tauri-apps/api/core";

export type Game = "league" | "valorant" | "tft";

export interface Account {
	puuid: string;
	riotId: string;
	label: string;
	savedAt: number;
	lastUsed: number;
	game: Game | null;
	rememberGame: boolean;
	expired: boolean;
}

export interface Identity {
	puuid: string;
	riotId: string;
	remembered: boolean;
}

export interface Settings {
	keepOpen: boolean;
}

/** A removed account kept for a while; `id` names its trash folder. */
export interface Trashed {
	id: string;
	puuid: string;
	riotId: string;
	label: string;
	removedAt: number;
}

/** A switch that didn't finish (the app closed or crashed mid-way). */
export interface Journal {
	from: string | null;
	fromLabel: string | null;
	to: string;
	toLabel: string;
	game: Game | null;
	step: number;
	startedAt: number;
}

export type LaunchStatus =
	| "signed-in"
	| "game-starting"
	/** The game isn't up to date. Riot's client takes it from here; Switcher doesn't start it later. */
	| "needs-update"
	/** Riot wants something from the player first, such as accepting new terms. */
	| "needs-player"
	| "wrong-account"
	| "timed-out"
	| "launch-refused";

/** Payload of the `launch-status` event. `run` matches what `switchAccount` returned. */
export interface LaunchEvent {
	run: number;
	puuid: string;
	game: Game | null;
	status: LaunchStatus;
	actualPuuid: string | null;
	httpStatus: number | null;
}

export interface Snapshot {
	accounts: Account[];
	current: Identity | null;
	riotRunning: boolean;
	/** A Riot or League client is open (leftover crash handlers don't count). */
	clientOpen: boolean;
	/** Names of every running game. */
	runningGames: string[];
	/** Games that certainly aren't on this PC. */
	notInstalled: Game[];
	clientPath: string | null;
	profilesDir: string;
	settings: Settings;
	trash: Trashed[];
	interrupted: Journal | null;
	compatWarning: string | null;
}

/** Backend error prefix meaning "games are running, confirm before closing them". Their names follow, split by `|`. */
export const GAME_RUNNING = "GAME_RUNNING:";

/** Backend error prefix meaning "the Riot Client is open, confirm before closing it" (adding only). */
export const CLIENT_RUNNING = "CLIENT_RUNNING:";

/** Backend error prefix from `restore`: the account is saved again, the rest is a plain sentence. */
export const ALREADY_SAVED = "ALREADY_SAVED:";

export const api = {
	state: () => invoke<Snapshot>("get_state"),
	saveCurrent: (label: string | null = null) => invoke<Account | null>("save_current", { label }),
	/** Resolves to the run id that tags this launch's `launch-status` events. */
	switchAccount: (puuid: string, game: Game | null, saveCurrent: boolean, force: boolean) =>
		invoke<number>("switch_account", { puuid, game, saveCurrent, force }),
	beginAdd: (saveCurrent: boolean, force: boolean, closeClient: boolean) =>
		invoke<void>("begin_add_account", { saveCurrent, force, closeClient }),
	/** While adding: someone signed in without "Stay signed in", so there's nothing to save. */
	signInNotKept: () => invoke<boolean>("sign_in_not_kept"),
	openRiotClient: () => invoke<void>("open_riot_client"),
	rename: (puuid: string, label: string) => invoke<void>("rename_account", { puuid, label }),
	setGame: (puuid: string, game: Game | null, remember: boolean) =>
		invoke<void>("set_account_game", { puuid, game, remember }),
	remove: (puuid: string, permanent: boolean) => invoke<void>("remove_account", { puuid, permanent }),
	restore: (id: string, replace: boolean) => invoke<Account>("restore_account", { id, replace }),
	deleteTrashed: (id: string) => invoke<void>("delete_trashed", { id }),
	dismissInterrupted: () => invoke<void>("dismiss_interrupted"),
	report: () => invoke<string>("diagnostics_report"),
	setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
	openFolder: () => invoke<void>("open_profiles_folder"),
};
