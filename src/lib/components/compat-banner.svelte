<!-- Riot changed how it stores sessions in a way Switcher may not handle yet. -->
<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { Button } from "$lib/components/ui/button/index.js";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
	import ClipboardCopyIcon from "@lucide/svelte/icons/clipboard-copy";

	let { reason }: { reason: string } = $props();
</script>

<div
	class="border-warning/25 bg-warning/6 flex items-center gap-3 rounded-[10px] border py-2 pr-2 pl-3.5 transition-opacity
		{app.busy ? 'opacity-60' : ''}"
	role="status"
>
	<TriangleAlertIcon class="text-warning size-4 shrink-0" />
	<p class="text-muted-foreground min-w-0 flex-1 text-[13px] leading-snug">
		<span class="text-foreground font-medium">Saved sessions may stop working.</span>
		{reason}
	</p>
	<Button variant="ghost" size="sm" class="shrink-0" disabled={app.reporting || app.busy} onclick={() => app.copyReport()}>
		<ClipboardCopyIcon class="text-muted-foreground" /> Copy report
	</Button>
</div>
