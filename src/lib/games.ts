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
	/** Icon colour; the icon square uses it at 15% as its tint. */
	accent: string;
}

export const GAMES: GameInfo[] = [
	{
		id: "league",
		name: "League of Legends",
		short: "League",
		sub: "Summoner's Rift, ARAM, Arena",
		icon: SwordsIcon,
		accent: "#d9bc80",
	},
	{
		id: "valorant",
		name: "VALORANT",
		short: "VALORANT",
		sub: "5v5 tactical shooter",
		icon: CrosshairIcon,
		accent: "#ff7a84",
	},
	{
		id: "tft",
		name: "Teamfight Tactics",
		short: "TFT",
		sub: "Opens in the League client",
		icon: CrownIcon,
		accent: "#5fd3c4",
	},
];

export const gameInfo = (id: Game | null) => GAMES.find((g) => g.id === id) ?? null;
