<!-- What's new + install progress. Can't be closed while installing. -->
<script lang="ts">
	import { updater } from "$lib/updater.svelte";
	import * as Dialog from "$lib/components/ui/dialog/index.js";
	import { Button } from "$lib/components/ui/button/index.js";
	import { Progress } from "$lib/components/ui/progress/index.js";
	import ArrowRightIcon from "@lucide/svelte/icons/arrow-right";
	import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";

	const u = $derived(updater.update);
	const p = $derived(updater.progress);
	const pct = $derived(p && p.total ? Math.min(100, Math.round((p.done / p.total) * 100)) : 0);
	const mb = (b: number) => (b / 1024 / 1024).toFixed(1);
</script>

<Dialog.Root open={updater.open && u !== null} onOpenChange={(o) => !p && (updater.open = o)}>
	<Dialog.Content
		class="sm:max-w-[480px]"
		showCloseButton={!p}
		interactOutsideBehavior={p ? "ignore" : "close"}
		escapeKeydownBehavior={p ? "ignore" : "close"}
	>
		{#if p}
			<Dialog.Header>
				<Dialog.Title>Updating to {u?.version}…</Dialog.Title>
				<Dialog.Description>Switcher closes and reopens by itself when it's done.</Dialog.Description>
			</Dialog.Header>
			<div class="grid gap-2.5">
				<Progress value={pct} class="h-2" />
				<div class="flex justify-between text-xs">
					<span class="text-muted-foreground">
						{#if p.total && p.done >= p.total}
							Installing…
						{:else if p.total}
							Downloading · {mb(p.done)} of {mb(p.total)} MB
						{:else}
							Starting download…
						{/if}
					</span>
					<span class="font-semibold">{pct}%</span>
				</div>
			</div>
		{:else}
			<Dialog.Header>
				<Dialog.Title>Switcher {u?.version} is available</Dialog.Title>
				<Dialog.Description>
					Updating takes a few seconds and restarts Switcher. Your Riot Client and any running game keep going.
				</Dialog.Description>
			</Dialog.Header>
			<div class="grid gap-4">
				<div class="flex items-center gap-2 font-mono text-xs font-semibold">
					<span class="bg-secondary text-muted-foreground rounded-md px-2.5 py-1">{updater.version}</span>
					<ArrowRightIcon class="text-muted-foreground size-3.5" />
					<span class="text-primary rounded-md bg-red-500/15 px-2.5 py-1">{u?.version}</span>
				</div>
				{#if updater.notes.length}
					<div class="bg-accent grid max-h-56 gap-2.5 overflow-y-auto rounded-lg p-4">
						<p class="text-muted-foreground text-[11px] font-semibold tracking-wide">WHAT'S NEW</p>
						{#each updater.notes as note, i (i)}
							<div class="flex gap-2.5 text-[13px] leading-normal">
								<span class="bg-primary mt-2 size-1.5 shrink-0 rounded-full"></span>
								<span>{note}</span>
							</div>
						{/each}
					</div>
				{/if}
			</div>
			<Dialog.Footer>
				<Button variant="ghost" onclick={() => (updater.open = false)}>Later</Button>
				<Button onclick={() => updater.install()}><RefreshCwIcon /> Update & restart</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
