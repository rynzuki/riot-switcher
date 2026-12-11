<script lang="ts">
	import type { GameInfo } from "$lib/games";
	import CheckIcon from "@lucide/svelte/icons/check";

	let { game, selected, disabled, onclick }: { game: GameInfo; selected: boolean; disabled: boolean; onclick: () => void } =
		$props();
	const Icon = $derived(game.icon);
</script>

<button
	class="bg-card group relative flex flex-1 flex-col overflow-hidden rounded-xl text-left outline-none transition-all
		focus-visible:ring-ring/50 focus-visible:ring-3 disabled:pointer-events-none disabled:opacity-50
		{selected ? 'ring-primary ring-2' : 'ring-border ring-1 hover:ring-foreground/25'}"
	{disabled}
	{onclick}
	aria-pressed={selected}
>
	<div class="relative h-26 w-full overflow-hidden" style="background: linear-gradient(160deg, {game.from}, {game.to})">
		<div
			class="absolute -top-12 -right-10 size-44 rounded-full transition-transform duration-500 group-hover:scale-125"
			style="background: radial-gradient(circle, {game.accent}55, {game.accent}00 70%)"
		></div>
		<Icon class="absolute bottom-4 left-5 size-10" style="color: {game.accent}" strokeWidth={1.75} />
		{#if selected}
			<span class="bg-primary text-primary-foreground absolute top-3 right-3 grid size-6 place-items-center rounded-full">
				<CheckIcon class="size-3.5" strokeWidth={3} />
			</span>
		{/if}
	</div>
	<div class="px-4 pt-3 pb-3.5">
		<p class="text-sm font-semibold">{game.name}</p>
		<p class="text-muted-foreground text-xs">{game.sub}</p>
	</div>
</button>
