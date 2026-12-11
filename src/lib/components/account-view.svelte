<script lang="ts">
	import { app } from "$lib/app.svelte";
	import type { Account } from "$lib/api";
	import { GAMES, gameInfo } from "$lib/games";
	import { timeAgo } from "$lib/format";
	import { Button } from "$lib/components/ui/button/index.js";
	import { Badge } from "$lib/components/ui/badge/index.js";
	import { Switch } from "$lib/components/ui/switch/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import GameCard from "./game-card.svelte";
	import SwitchProgress from "./switch-progress.svelte";
	import PencilIcon from "@lucide/svelte/icons/pencil";
	import Trash2Icon from "@lucide/svelte/icons/trash-2";
	import PlayIcon from "@lucide/svelte/icons/play";
	import MonitorIcon from "@lucide/svelte/icons/monitor";
	import ArrowRightIcon from "@lucide/svelte/icons/arrow-right";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
	import LogInIcon from "@lucide/svelte/icons/log-in";

	let { acc }: { acc: Account } = $props();

	const signedIn = $derived(app.current?.puuid === acc.puuid);
	const game = $derived(gameInfo(app.game)!);
	const fromLabel = $derived(app.currentAccount?.label ?? app.current?.riotId ?? null);
	const noClient = $derived(app.snap !== null && !app.snap.clientPath);
	const explainer = $derived.by(() => {
		if (noClient) return "The Riot Client isn't installed, or isn't where Riot's install list says it is.";
		if (acc.expired) return `Sign in to ${acc.label} again before you can switch to it.`;
		if (signedIn) return `You're already signed in as ${acc.label}. ${game.name} starts right away.`;
		if (fromLabel) return `Closes the Riot Client, saves ${fromLabel}'s session, signs in as ${acc.label} and starts ${game.name}.`;
		return `Signs in as ${acc.label} and starts ${game.name}.`;
	});

	function play(withGame: boolean) {
		app.perform({ kind: "switch", puuid: acc.puuid, game: withGame ? app.game : null });
	}
</script>

<section class="flex min-w-0 flex-1 flex-col gap-6 overflow-y-auto px-10 pt-6 pb-5">
	<header class="flex items-center gap-5">
		<AccountAvatar puuid={acc.puuid} label={acc.label} class="size-18 text-2xl" />
		<div class="min-w-0 flex-1">
			<div class="flex items-baseline gap-2.5">
				<h1 class="truncate text-[28px] leading-tight font-semibold tracking-tight">{acc.label}</h1>
				{#if acc.riotId !== acc.label}<span class="text-muted-foreground truncate text-[15px]">{acc.riotId}</span>{/if}
			</div>
			<div class="mt-1.5 flex gap-1.5">
				{#if acc.expired}
					<Badge variant="destructive">Session expired</Badge>
				{:else if signedIn}
					<Badge variant="outline"><span class="bg-success size-1.5 rounded-full"></span>Signed in now</Badge>
				{:else}
					<Badge variant="outline">Not signed in</Badge>
				{/if}
				<Badge variant="secondary">Session saved {timeAgo(acc.savedAt)}</Badge>
			</div>
		</div>
		<div class="flex gap-2">
			<Button variant="outline" size="icon" title="Rename" disabled={app.busy} onclick={() => (app.renaming = acc)}>
				<PencilIcon />
			</Button>
			<Button variant="outline" size="icon" title="Remove" disabled={app.busy} onclick={() => (app.removing = acc)}>
				<Trash2Icon />
			</Button>
		</div>
	</header>

	{#if acc.expired}
		<div class="border-warning/35 bg-warning/8 flex items-center gap-3.5 rounded-xl border px-4 py-3.5">
			<TriangleAlertIcon class="text-warning size-5 shrink-0" />
			<div class="min-w-0 flex-1">
				<p class="text-sm font-semibold">Riot signed this account out</p>
				<p class="text-muted-foreground text-xs">
					Usually after a password change, a sign-out on another device or a long break. Sign in once and the saved
					session works again.
				</p>
			</div>
			<Button variant="outline" disabled={app.busy} onclick={() => app.perform({ kind: "add", reauth: acc })}>
				<LogInIcon /> Sign in again
			</Button>
		</div>
	{/if}

	<div class="flex flex-col gap-3.5">
		<div>
			<h2 class="text-base font-semibold">Launch into</h2>
			<p class="text-muted-foreground text-[13px]">
				The game starts right after the switch, skipping the Riot Client home screen.
			</p>
		</div>
		<div class="flex gap-4">
			{#each GAMES as g (g.id)}
				<GameCard game={g} selected={app.game === g.id} disabled={app.busy} onclick={() => app.pickGame(g.id)} />
			{/each}
		</div>
	</div>

	<label class="flex cursor-pointer items-center gap-4 rounded-xl px-4 py-3.5 ring-1 ring-border">
		<span class="flex-1">
			<span class="block text-sm font-medium">Remember game for this account</span>
			<span class="text-muted-foreground block text-xs">
				{acc.label} always opens {acc.rememberGame && acc.game ? gameInfo(acc.game)?.name : game.name} unless you pick
				another game.
			</span>
		</span>
		<Switch checked={acc.rememberGame} disabled={app.busy} onCheckedChange={(v) => app.setRemember(v)} />
	</label>

	<div class="flex-1"></div>

	{#if app.run}
		<SwitchProgress run={app.run} />
	{:else}
		<div class="bg-card flex items-center gap-4 rounded-xl py-4 pr-4 pl-5 ring-1 ring-border">
			<div class="min-w-0 flex-1">
				<p class="flex items-center gap-2 text-sm">
					{#if fromLabel && !signedIn}
						<span class="text-muted-foreground font-medium">{fromLabel}</span>
						<ArrowRightIcon class="text-muted-foreground size-3.5" />
					{/if}
					<span class="font-semibold">{acc.label}</span>
					<span class="text-muted-foreground">· {game.name}</span>
				</p>
				<p class="text-muted-foreground mt-0.5 text-xs">{explainer}</p>
			</div>
			<Button variant="ghost" size="lg" class="px-4" disabled={acc.expired || noClient} onclick={() => play(false)}>
				<MonitorIcon /> Riot Client only
			</Button>
			<Button size="lg" class="h-12 px-7 text-[15px] font-semibold" disabled={acc.expired || noClient} onclick={() => play(true)}>
				<PlayIcon class="size-4.5" />
				{signedIn ? "Play" : "Switch & play"}
			</Button>
		</div>
	{/if}
</section>
