<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { Button } from "$lib/components/ui/button/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import UserPlusIcon from "@lucide/svelte/icons/user-plus";
	import SettingsIcon from "@lucide/svelte/icons/settings";
	import ArrowDownToLineIcon from "@lucide/svelte/icons/arrow-down-to-line";
	import { updater } from "$lib/updater.svelte";
</script>

<aside class="bg-sidebar text-sidebar-foreground flex w-68 shrink-0 flex-col border-r px-3 pt-4 pb-3">
	<div class="flex items-center justify-between px-2.5 pb-2 transition-opacity {app.busy ? 'opacity-60' : ''}">
		<h2 class="text-[13px] font-semibold">Accounts</h2>
		<span class="text-muted-foreground text-xs">{app.accounts.length} saved</span>
	</div>

	<nav class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto transition-opacity {app.busy ? 'opacity-60' : ''}">
		{#each app.accounts as acc (acc.puuid)}
			{@const active = acc.puuid === app.selectedId}
			{@const signedIn = acc.puuid === app.current?.puuid}
			<button
				class="flex h-12 w-full shrink-0 items-center gap-2.5 rounded-lg px-2.5 text-left transition-colors outline-none
					focus-visible:ring-ring focus-visible:ring-2 focus-visible:ring-inset
					{active ? 'bg-sidebar-accent' : 'hover:bg-sidebar-accent/60'}"
				aria-current={active ? "true" : undefined}
				disabled={app.busy}
				onclick={() => app.select(acc.puuid)}
			>
				<AccountAvatar puuid={acc.puuid} label={acc.label} />
				<span class="min-w-0 flex-1">
					<span class="block truncate text-sm font-medium">{acc.label}</span>
					{#if acc.riotId !== acc.label}<span class="text-muted-foreground block truncate text-xs">{acc.riotId}</span>{/if}
				</span>
				{#if acc.expired}
					<span class="text-muted-foreground flex shrink-0 items-center gap-1.5 text-xs">
						<span class="bg-warning size-[7px] rounded-full"></span>Expired
					</span>
				{:else if signedIn}
					<span class="text-muted-foreground flex shrink-0 items-center gap-1.5 text-xs">
						<span class="bg-success size-[7px] rounded-full"></span>Signed in
					</span>
				{/if}
			</button>
		{/each}
	</nav>

	{#if updater.update && !updater.progress}
		<div class="bg-card mb-2 flex items-center gap-2.5 rounded-[10px] border border-input p-3">
			<div class="bg-accent grid size-[30px] shrink-0 place-items-center rounded-lg">
				<ArrowDownToLineIcon class="size-4" />
			</div>
			<div class="min-w-0">
				<p class="text-[13px] leading-tight font-semibold">Update available</p>
				<p class="text-muted-foreground text-xs">Version {updater.update.version}</p>
				<button
					class="text-muted-foreground hover:text-foreground mt-0.5 rounded-sm text-[13px] font-medium underline underline-offset-3
						outline-none focus-visible:ring-ring focus-visible:ring-2"
					onclick={() => (updater.open = true)}
				>
					See what's new
				</button>
			</div>
		</div>
	{/if}

	<div class="flex flex-col gap-0.5 border-t pt-2 transition-opacity {app.busy ? 'opacity-60' : ''}">
		<Button variant="ghost" class="w-full justify-start" disabled={app.busy} onclick={() => app.perform({ kind: "add", reauth: null })}>
			<UserPlusIcon class="text-muted-foreground" /> Add account
		</Button>
		<Button variant="ghost" class="w-full justify-start" onclick={() => (app.settingsOpen = true)}>
			<SettingsIcon class="text-muted-foreground" /> Settings
		</Button>
	</div>
</aside>
