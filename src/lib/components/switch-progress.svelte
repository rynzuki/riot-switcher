<script lang="ts">
	import type { SwitchRun } from "$lib/app.svelte";
	import { gameInfo } from "$lib/games";
	import { Progress } from "$lib/components/ui/progress/index.js";
	import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
	import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
	import CircleIcon from "@lucide/svelte/icons/circle";

	let { run }: { run: SwitchRun } = $props();

	const game = $derived(gameInfo(run.game));
	const start = $derived(game ? `Starting ${game.name}` : "Opening the Riot Client");
	// Step labels stay short and name-free so four of them fit the narrowest window;
	// the account names live in the title.
	const steps = $derived(
		[
			{ id: 0, label: "Close Riot" },
			{ id: 1, label: run.fromLabel ? "Save session" : "Check session" },
			{ id: 2, label: "Sign in" },
			{ id: 3, label: game ? `Start ${game.short}` : "Open Riot" },
		].filter((s) => !run.same || s.id === 3)
	);
	// After the steps, the last one stays active until Riot confirms the sign-in or the game start.
	const launching = $derived(
		run.step >= 4 && !run.confirmed && (run.launch === "waiting" || run.launch === "signed-in")
	);
	const finished = $derived(run.step >= 4 && !launching);
	const current = $derived(launching ? 3 : run.step);
	const doneCount = $derived(steps.filter((s) => s.id < current).length);
	const switching = $derived(run.fromLabel ? `Switching from ${run.fromLabel} to ${run.toLabel}…` : `Switching to ${run.toLabel}…`);
	const title = $derived.by(() => {
		if (finished)
			return game && run.launch === "game-starting"
				? `Signed in as ${run.toLabel} · ${game.name} is starting`
				: `Signed in as ${run.toLabel}`;
		if (launching) return `${start}…`;
		return run.same ? `${start}…` : switching;
	});
	const meta = $derived.by(() => {
		if (finished) return "Done";
		if (run.launch === "signed-in") return `Signed in as ${run.toLabel}`;
		if (launching) return "Waiting for Riot";
		return `Step ${Math.min(doneCount + 1, steps.length)} of ${steps.length}`;
	});
	const progress = $derived(
		finished ? 100 : ((doneCount + (run.launch === "signed-in" ? 0.75 : 0.5)) / steps.length) * 100
	);
</script>

<footer class="bg-sidebar flex shrink-0 flex-col gap-3.5 border-t pt-4.5 pr-6 pb-5 pl-8" aria-live="polite">
	<div class="flex items-center justify-between gap-4">
		<div class="flex min-w-0 items-center gap-2.5">
			{#if finished}
				<CircleCheckIcon class="text-success size-4.5 shrink-0" />
			{:else}
				<LoaderCircleIcon class="text-accent-text size-4.5 shrink-0 animate-spin" />
			{/if}
			<p class="truncate text-[15px] font-semibold">{title}</p>
		</div>
		<p class="text-muted-foreground shrink-0 truncate text-[13px]">{meta}</p>
	</div>
	<Progress class="h-1" value={progress} />
	<div class="flex gap-2">
		{#each steps as s (s.id)}
			{@const state = finished || s.id < current ? "done" : s.id === current ? "active" : "todo"}
			<div
				class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-[13px]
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
