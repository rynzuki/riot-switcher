<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { Button } from "$lib/components/ui/button/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import UsersIcon from "@lucide/svelte/icons/users";
	import UserPlusIcon from "@lucide/svelte/icons/user-plus";
	import SettingsIcon from "@lucide/svelte/icons/settings";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
	import ArrowDownToLineIcon from "@lucide/svelte/icons/arrow-down-to-line";
	import SparklesIcon from "@lucide/svelte/icons/sparkles";
	import { updater } from "$lib/updater.svelte";

	const summary = $derived(
		`${app.accounts.length} saved · ${app.current ? (app.currentAccount ? "1 signed in" : "unsaved sign-in") : "nobody signed in"}`
	);
</script>

<aside class="bg-sidebar text-sidebar-foreground flex w-66 shrink-0 flex-col border-r">
	<div class="flex items-center gap-2.5 p-4 pb-3">
		<div class="bg-sidebar-accent grid size-8 place-items-center rounded-lg">
			<UsersIcon class="size-4" />
		</div>
		<div class="min-w-0">
			<p class="text-sm leading-tight font-semibold">Accounts</p>
			<p class="text-muted-foreground truncate text-xs">{summary}</p>
		</div>
	</div>

	<p class="text-muted-foreground px-4 pt-3 pb-1.5 text-xs font-medium">Saved accounts</p>
	<nav class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2">
		{#each app.accounts as acc (acc.puuid)}
			{@const active = acc.puuid === app.selectedId}
			<button
				class="flex w-full items-center gap-2.5 rounded-md px-2 py-2 text-left transition-colors disabled:opacity-60
					{active ? 'bg-sidebar-accent' : 'hover:bg-sidebar-accent/50'}"
				disabled={app.busy}
				onclick={() => app.select(acc.puuid)}
			>
				<AccountAvatar puuid={acc.puuid} label={acc.label} />
				<span class="min-w-0 flex-1">
					<span class="block truncate text-sm font-medium">{acc.label}</span>
					{#if acc.riotId !== acc.label}<span class="text-muted-foreground block truncate text-xs">{acc.riotId}</span>{/if}
				</span>
				{#if acc.expired}
					<TriangleAlertIcon class="text-warning size-3.5 shrink-0" aria-label="Session expired" />
				{:else if acc.puuid === app.current?.puuid}
					<span class="bg-success mr-1 size-2 shrink-0 rounded-full" title="Signed in now"></span>
				{/if}
			</button>
		{/each}
	</nav>

	<div class="flex flex-col gap-1 border-t p-3">
		{#if updater.update && !updater.progress}
			<div class="bg-accent mb-1 grid gap-2.5 rounded-xl border p-3">
				<div class="flex items-center gap-2.5">
					<div class="grid size-7 place-items-center rounded-lg bg-red-500/15">
						<ArrowDownToLineIcon class="text-primary size-3.5" />
					</div>
					<div class="min-w-0">
						<p class="text-[13px] leading-tight font-semibold">Update available</p>
						<p class="text-muted-foreground text-xs">Version {updater.update.version}</p>
					</div>
				</div>
				<Button class="w-full" onclick={() => (updater.open = true)}><SparklesIcon /> See what's new</Button>
			</div>
		{/if}
		<Button variant="outline" class="w-full" disabled={app.busy} onclick={() => app.perform({ kind: "add", reauth: null })}>
			<UserPlusIcon /> Add account
		</Button>
		<Button variant="ghost" class="w-full" onclick={() => (app.settingsOpen = true)}>
			<SettingsIcon /> Settings
		</Button>
	</div>
</aside>
