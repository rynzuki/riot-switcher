import type { Component } from "svelte";
import SwordsIcon from "@lucide/svelte/icons/swords";
import CrosshairIcon from "@lucide/svelte/icons/crosshair";
import CrownIcon from "@lucide/svelte/icons/crown";
import type { Game } from "./api";

export interface GameInfo {
	id: Game;
	name: string;
	short: string;
	sub: string;
	icon: Component;
	from: string;
	to: string;
	accent: string;
}

export const GAMES: GameInfo[] = [
	{
		id: "league",
		name: "League of Legends",
		short: "League",
		sub: "Summoner's Rift, ARAM, Arena",
		icon: SwordsIcon,
		from: "#0a1428",
		to: "#1e3a5f",
		accent: "#c8aa6e",
	},
	{
		id: "valorant",
		name: "VALORANT",
		short: "VALORANT",
		sub: "5v5 tactical shooter",
		icon: CrosshairIcon,
		from: "#2a0a0e",
		to: "#7a1420",
		accent: "#ff4655",
	},
	{
		id: "tft",
		name: "Teamfight Tactics",
		short: "TFT",
		sub: "Opens in the League client",
		icon: CrownIcon,
		from: "#1a0f2e",
		to: "#4a2a6e",
		accent: "#e8c46a",
	},
];

export const gameInfo = (id: Game | null) => GAMES.find((g) => g.id === id) ?? null;
