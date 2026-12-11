<script lang="ts">
	import type { GameInfo } from "$lib/games";

	let {
		game,
		selected,
		disabled,
		onclick,
	}: { game: GameInfo; selected: boolean; disabled: boolean; onclick: () => void } = $props();
	const Icon = $derived(game.icon);
</script>

<button
	type="button"
	role="radio"
	aria-checked={selected}
	class="bg-card flex h-15 w-full items-center gap-3 rounded-[10px] border px-3.5 text-left transition-colors outline-none
		focus-visible:ring-ring focus-visible:ring-offset-background focus-visible:ring-2 focus-visible:ring-offset-2
		disabled:pointer-events-none
		{selected ? 'border-primary shadow-[inset_0_0_0_0.5px_var(--primary)]' : 'hover:bg-accent border-border'}"
	{disabled}
	{onclick}
>
	<span class="grid size-10 shrink-0 place-items-center rounded-lg" style="background: {game.accent}26">
		<Icon class="size-5" style="color: {game.accent}" />
	</span>
	<span class="min-w-0 flex-1">
		<span class="block text-sm font-semibold">{game.name}</span>
		<span class="text-muted-foreground block truncate text-xs">{game.sub}</span>
	</span>
	<span
		class="grid size-[18px] shrink-0 place-items-center rounded-full border-[1.5px]
			{selected ? 'border-primary' : 'border-input'}"
	>
		{#if selected}<span class="bg-primary size-2 rounded-full"></span>{/if}
	</span>
</button>
