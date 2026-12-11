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

export interface Snapshot {
	accounts: Account[];
	current: Identity | null;
	riotRunning: boolean;
	runningGame: string | null;
	clientPath: string | null;
	profilesDir: string;
	settings: Settings;
}

/** Backend error prefix meaning "a game is running, confirm before closing it". */
export const GAME_RUNNING = "GAME_RUNNING:";

export const api = {
	state: () => invoke<Snapshot>("get_state"),
	saveCurrent: (label: string | null = null) => invoke<Account | null>("save_current", { label }),
	switchAccount: (puuid: string, game: Game | null, saveCurrent: boolean, force: boolean) =>
		invoke<void>("switch_account", { puuid, game, saveCurrent, force }),
	beginAdd: (saveCurrent: boolean, force: boolean) => invoke<void>("begin_add_account", { saveCurrent, force }),
	openRiotClient: () => invoke<void>("open_riot_client"),
	rename: (puuid: string, label: string) => invoke<void>("rename_account", { puuid, label }),
	setGame: (puuid: string, game: Game | null, remember: boolean) =>
		invoke<void>("set_account_game", { puuid, game, remember }),
	remove: (puuid: string) => invoke<void>("remove_account", { puuid }),
	setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
	openFolder: () => invoke<void>("open_profiles_folder"),
};
