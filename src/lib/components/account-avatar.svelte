<script lang="ts">
	import { accountColor, initials } from "$lib/format";
	import { cn } from "$lib/utils";

	let { puuid, label, class: className = "size-8 text-xs" }: { puuid: string; label: string; class?: string } = $props();
	const color = $derived(accountColor(puuid));
</script>

<div
	class={cn("grid shrink-0 place-items-center rounded-full font-semibold", className)}
	style="background: {color}33; color: {color}"
>
	{initials(label)}
</div>
