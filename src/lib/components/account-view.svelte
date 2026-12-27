<script lang="ts">
	import { app } from "$lib/app.svelte";
	import type { Account } from "$lib/api";
	import { GAMES, gameInfo } from "$lib/games";
	import { timeAgo } from "$lib/format";
	import { Button } from "$lib/components/ui/button/index.js";
	import { Switch } from "$lib/components/ui/switch/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import { keysInert } from "./accounts-sidebar.svelte";
	import GameCard from "./game-card.svelte";
	import SwitchProgress from "./switch-progress.svelte";
	import PencilIcon from "@lucide/svelte/icons/pencil";
	import Trash2Icon from "@lucide/svelte/icons/trash-2";
	import PlayIcon from "@lucide/svelte/icons/play";
	import MonitorIcon from "@lucide/svelte/icons/monitor";
	import ArrowRightIcon from "@lucide/svelte/icons/arrow-right";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
	import LogInIcon from "@lucide/svelte/icons/log-in";
	import CornerDownLeftIcon from "@lucide/svelte/icons/corner-down-left";

	let { acc }: { acc: Account } = $props();

	const signedIn = $derived(app.current?.puuid === acc.puuid);
	const game = $derived(gameInfo(app.game)!);
	const fromLabel = $derived(app.currentAccount?.label ?? app.current?.riotId ?? null);
	const noClient = $derived(app.snap !== null && !app.snap.clientPath);
	const blocked = $derived(acc.expired || noClient);
	const missing = $derived(app.isMissing(app.game));
	/** The route line says what happens; a second line only appears when something blocks it. */
	const blocker = $derived(
		noClient
			? "Riot Client not found"
			: acc.expired
				? "Session expired, sign in again to switch"
				: missing
					? "Not installed, get it in the Riot Client"
					: null
	);
	/** The long form, kept as a tooltip on the route for anyone who wants the detail. */
	const explainer = $derived.by(() => {
		if (noClient) return "The Riot Client isn't installed, or isn't where Riot's install list says it is.";
		if (acc.expired) return `Sign in to ${acc.label} again before you can switch to it.`;
		if (missing)
			return `${game.name} isn't installed on this PC. Choose Riot Client only to ${signedIn ? "open the client" : `sign in as ${acc.label}`} and install it there.`;
		if (signedIn) return `You're already signed in as ${acc.label}. ${game.name} starts right away.`;
		if (fromLabel) return `Closes the Riot Client, saves ${fromLabel}'s session, signs in as ${acc.label} and starts ${game.name}.`;
		return `Signs in as ${acc.label} and starts ${game.name}.`;
	});
	const status = $derived(
		app.run && !app.run.same
			? { dot: "bg-muted-foreground", text: "Signing in…", strong: true }
			: acc.expired
				? { dot: "bg-warning", text: "Session expired", warn: true }
				: signedIn
					? { dot: "bg-success", text: "Signed in now" }
					: { dot: "bg-faint-foreground", text: "Not signed in" }
	);

	function play(withGame: boolean) {
		app.perform({ kind: "switch", puuid: acc.puuid, game: withGame ? app.game : null });
	}

	// Enter switches and plays, unless the key belongs to something else: a field being typed in
	// (other than the account filter), a focused button (other than a game option or the selected
	// row), an open dialog or a running switch.
	function onkeydown(e: KeyboardEvent) {
		if (e.key !== "Enter" || e.repeat || e.isComposing || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
		if (blocked || missing || keysInert(e.target)) return;
		// The filter hides this account: Enter must not play something that isn't on screen.
		if (!app.visibleAccounts.some((a) => a.puuid === acc.puuid)) return;
		const t = e.target as HTMLElement | null;
		const free = !t || t === document.body || t.closest("[data-enter-plays]");
		if (!free) return;
		e.preventDefault();
		play(true);
	}

	// Arrows move within the game options (a radio group) instead of reaching the sidebar's
	// account navigation, which skips events whose default was prevented.
	function onGameKey(e: KeyboardEvent) {
		const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
		if (!step || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
		e.preventDefault();
		if (app.busy) return;
		const i = GAMES.findIndex((g) => g.id === app.game);
		const next = (i + step + GAMES.length) % GAMES.length;
		app.pickGame(GAMES[next].id);
		(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[role=radio]")[next]?.focus();
	}
</script>

<svelte:window {onkeydown} />

<section class="flex min-h-0 min-w-0 flex-1 flex-col">
	<div class="flex min-h-0 flex-1 flex-col gap-7 overflow-y-auto px-8 pt-7 pb-6">
		<header class="flex items-center gap-4">
			<AccountAvatar puuid={acc.puuid} label={acc.label} class="size-14 text-xl" />
			<div class="min-w-0 flex-1">
				<div class="flex items-baseline gap-2.5">
					<h1 class="truncate text-2xl leading-tight font-semibold">{acc.label}</h1>
					{#if acc.riotId !== acc.label}<span class="text-muted-foreground truncate text-sm">{acc.riotId}</span>{/if}
				</div>
				<p class="text-muted-foreground mt-1 flex items-center gap-2 text-[13px]">
					<span class="size-[7px] rounded-full {status.dot}"></span>
					<span class={status.warn ? "text-warning" : status.strong ? "text-foreground" : ""}>{status.text}</span>
					<span class="text-faint-foreground">·</span>
					<span>Session saved {timeAgo(acc.savedAt)}</span>
				</p>
			</div>
			<div class="flex gap-2 transition-opacity {app.busy ? 'opacity-60' : ''}">
				<Button variant="outline" size="icon-sm" title="Rename" disabled={app.busy} onclick={() => (app.renaming = acc)}>
					<PencilIcon class="text-muted-foreground" />
				</Button>
				<Button variant="outline" size="icon-sm" title="Remove" disabled={app.busy} onclick={() => (app.removing = acc)}>
					<Trash2Icon class="text-muted-foreground" />
				</Button>
			</div>
		</header>

		{#if acc.expired}
			<div class="border-warning/25 bg-warning/6 flex items-center gap-3.5 rounded-[10px] border p-4">
				<TriangleAlertIcon class="text-warning size-5 shrink-0" />
				<div class="min-w-0 flex-1">
					<p class="text-sm font-semibold">Riot signed this account out</p>
					<p class="text-muted-foreground text-[13px] leading-relaxed">
						Usually after a password change, a sign-out on another device or a long break. Sign in once and the saved
						session works again.
					</p>
				</div>
				<Button variant="outline" disabled={app.busy} onclick={() => app.perform({ kind: "add", reauth: acc })}>
					<LogInIcon class="text-muted-foreground" /> Sign in again
				</Button>
			</div>
		{/if}

		<div class="flex flex-col gap-3 transition-opacity {app.busy ? 'opacity-60' : ''}">
			<div>
				<h2 class="text-base font-semibold">Launch into</h2>
				<p class="text-muted-foreground mt-0.5 text-[13px]">
					The game starts right after the switch, skipping the Riot Client home screen.
				</p>
			</div>
			<div role="radiogroup" aria-label="Game" class="flex flex-col gap-2" data-enter-plays tabindex="-1" onkeydown={onGameKey}>
				{#each GAMES as g (g.id)}
					<GameCard
						game={g}
						selected={app.game === g.id}
						disabled={app.busy}
						missing={app.isMissing(g.id)}
						onclick={() => app.pickGame(g.id)}
					/>
				{/each}
			</div>
		</div>

		<label
			class="flex cursor-pointer items-center gap-4 rounded-[10px] border px-4 py-3.5 transition-opacity
				{app.busy ? 'opacity-60' : ''}"
		>
			<span class="flex-1">
				<span class="block text-sm font-medium">Remember game for this account</span>
				<span class="text-muted-foreground block text-[13px]">
					{acc.label} always opens {acc.rememberGame && acc.game ? gameInfo(acc.game)?.name : game.name} unless you pick
					another game.
				</span>
			</span>
			<Switch checked={acc.rememberGame} disabled={app.busy} onCheckedChange={(v) => app.setRemember(v)} />
		</label>
	</div>

	{#if app.run}
		<SwitchProgress run={app.run} />
	{:else}
		<footer class="bg-sidebar flex h-20 shrink-0 items-center gap-3 border-t pr-6 pl-8">
			<div class="min-w-0 flex-1" title={explainer}>
				<p class="flex items-center gap-2 text-sm">
					{#if fromLabel && !signedIn}
						<span class="text-muted-foreground truncate font-medium">{fromLabel}</span>
						<ArrowRightIcon class="text-faint-foreground size-3.5 shrink-0" />
					{/if}
					<span class="truncate font-semibold">{acc.label}</span>
					<span class="text-faint-foreground">·</span>
					<span class="shrink-0 font-medium">{game.name}</span>
				</p>
				{#if blocker}
					<p class="text-muted-foreground mt-1 flex items-center gap-1.5 text-xs">
						<span class="bg-warning size-[7px] shrink-0 rounded-full"></span>{blocker}
					</p>
				{/if}
			</div>
			<Button variant="outline" disabled={blocked} onclick={() => play(false)}>
				<MonitorIcon class="text-muted-foreground" /> Riot Client only
			</Button>
			<Button class="pr-2" disabled={blocked || missing} onclick={() => play(true)}>
				<PlayIcon />
				{signedIn ? "Play" : "Switch & play"}
				<kbd class="ml-1 grid h-5 place-items-center rounded bg-white/15 px-1.5" title="Enter">
					<CornerDownLeftIcon class="size-3" />
					<span class="sr-only">Enter</span>
				</kbd>
			</Button>
		</footer>
	{/if}
</section>
