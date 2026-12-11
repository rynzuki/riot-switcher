<script lang="ts">
	import type { SwitchRun } from "$lib/app.svelte";
	import { gameInfo } from "$lib/games";
	import { Progress } from "$lib/components/ui/progress/index.js";
	import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
	import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
	import CircleIcon from "@lucide/svelte/icons/circle";

	let { run }: { run: SwitchRun } = $props();

	const start = $derived(gameInfo(run.game) ? `Starting ${gameInfo(run.game)!.name}` : "Opening the Riot Client");
	const steps = $derived(
		[
			{ id: 0, label: "Close Riot Client" },
			{ id: 1, label: run.fromLabel ? `Save ${run.fromLabel}'s session` : "Check current session" },
			{ id: 2, label: `Sign in as ${run.toLabel}` },
			{ id: 3, label: start },
		].filter((s) => !run.same || s.id === 3)
	);
	const doneCount = $derived(steps.filter((s) => s.id < run.step).length);
	const finished = $derived(run.step >= 4);
	const title = $derived(finished ? (run.same ? start : `Signed in as ${run.toLabel}`) : run.same ? `${start}…` : `Switching to ${run.toLabel}…`);
</script>

<footer class="bg-sidebar flex shrink-0 flex-col gap-3.5 border-t pt-4.5 pr-6 pb-5 pl-8" aria-live="polite">
	<div class="flex items-center justify-between">
		<div class="flex items-center gap-2.5">
			{#if finished}
				<CircleCheckIcon class="text-success size-4.5" />
			{:else}
				<LoaderCircleIcon class="text-accent-text size-4.5 animate-spin" />
			{/if}
			<p class="text-[15px] font-semibold">{title}</p>
		</div>
		<p class="text-muted-foreground text-[13px]">
			{finished ? "Done" : `Step ${Math.min(doneCount + 1, steps.length)} of ${steps.length}`}
		</p>
	</div>
	<Progress class="h-1" value={finished ? 100 : ((doneCount + 0.5) / steps.length) * 100} />
	<div class="flex gap-2">
		{#each steps as s (s.id)}
			{@const state = finished || s.id < run.step ? "done" : s.id === run.step ? "active" : "todo"}
			<div
				class="flex flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-[13px]
					{state === 'active' ? 'bg-accent font-semibold' : ''} {state === 'todo' ? 'text-muted-foreground' : ''}"
			>
				{#if state === "done"}
					<CircleCheckIcon class="text-success size-4 shrink-0" />
				{:else if state === "active"}
					<LoaderCircleIcon class="text-accent-text size-4 shrink-0 animate-spin" />
				{:else}
					<CircleIcon class="text-faint-foreground size-4 shrink-0" />
				{/if}
				<span class="truncate">{s.label}</span>
			</div>
		{/each}
	</div>
</footer>
