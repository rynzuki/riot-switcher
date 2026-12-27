<!-- A switch that didn't finish (Switcher closed mid-way) and needs the user to pick a side. -->
<script lang="ts">
	import { app } from "$lib/app.svelte";
	import type { Journal } from "$lib/api";
	import { gameInfo } from "$lib/games";
	import { Button } from "$lib/components/ui/button/index.js";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
	import XIcon from "@lucide/svelte/icons/x";

	let { journal }: { journal: Journal } = $props();

	const to = $derived(app.accounts.find((a) => a.puuid === journal.to) ?? null);
	const from = $derived(journal.from ? (app.accounts.find((a) => a.puuid === journal.from) ?? null) : null);
	const toLabel = $derived(to?.label ?? journal.toLabel);
	const fromLabel = $derived(from?.label ?? journal.fromLabel);
	/** A game that isn't installed must not keep the switch from being finished. */
	const game = $derived(app.isMissing(journal.game) ? null : gameInfo(journal.game));
</script>

<div
	class="border-warning/25 bg-warning/6 flex items-center gap-3.5 rounded-[10px] border p-4 transition-opacity
		{app.busy ? 'opacity-60' : ''}"
	role="status"
>
	<TriangleAlertIcon class="text-warning size-5 shrink-0" />
	<div class="min-w-0 flex-1">
		<p class="text-sm font-semibold">The last switch didn't finish</p>
		<p class="text-muted-foreground text-[13px] leading-relaxed">
			Switcher closed while switching {fromLabel ? `from ${fromLabel} ` : ""}to {toLabel}, so the Riot Client may not be
			signed in as either.
		</p>
	</div>
	<div class="flex shrink-0 items-center gap-2">
		{#if from}
			<Button
				variant="outline"
				disabled={app.busy}
				onclick={() => app.perform({ kind: "switch", puuid: from.puuid, game: null })}
			>
				Back to {from.label}
			</Button>
		{/if}
		{#if to}
			<Button
				variant="outline"
				disabled={app.busy || to.expired}
				title={game ? `Signs in as ${to.label} and starts ${game.name}` : `Signs in as ${to.label}`}
				onclick={() => app.perform({ kind: "switch", puuid: to.puuid, game: game?.id ?? null })}
			>
				Finish switch
			</Button>
		{/if}
		<Button
			variant="ghost"
			size="icon-sm"
			title="Dismiss"
			aria-label="Dismiss"
			disabled={app.busy}
			onclick={() => app.dismissInterrupted()}
		>
			<XIcon class="text-muted-foreground" />
		</Button>
	</div>
</div>
