<!-- Rename, remove and settings. -->
<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { api } from "$lib/api";
	import * as Dialog from "$lib/components/ui/dialog/index.js";
	import * as AlertDialog from "$lib/components/ui/alert-dialog/index.js";
	import { Button } from "$lib/components/ui/button/index.js";
	import { Input } from "$lib/components/ui/input/index.js";
	import { Label } from "$lib/components/ui/label/index.js";
	import { Switch } from "$lib/components/ui/switch/index.js";
	import FolderOpenIcon from "@lucide/svelte/icons/folder-open";
	import ShieldCheckIcon from "@lucide/svelte/icons/shield-check";
	import ArrowDownToLineIcon from "@lucide/svelte/icons/arrow-down-to-line";
	import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
	import { Badge } from "$lib/components/ui/badge/index.js";
	import { timeAgo } from "$lib/format";
	import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
	import { updater } from "$lib/updater.svelte";
	import { onMount } from "svelte";
	import { getVersion } from "@tauri-apps/api/app";

	onMount(async () => {
		if (!updater.version) updater.version = await getVersion();
	});

	let label = $state("");
	$effect(() => {
		if (app.renaming) label = app.renaming.label;
	});

	async function saveRename(e: SubmitEvent) {
		e.preventDefault();
		if (app.renaming && label.trim()) await app.rename(app.renaming, label);
		app.renaming = null;
	}
</script>

<Dialog.Root open={app.renaming !== null} onOpenChange={(o) => !o && (app.renaming = null)}>
	<Dialog.Content class="sm:max-w-[400px]">
		<form class="grid gap-5" onsubmit={saveRename}>
			<Dialog.Header>
				<Dialog.Title>Rename account</Dialog.Title>
				<Dialog.Description>Only changes the name in Switcher. Your Riot ID stays {app.renaming?.riotId}.</Dialog.Description>
			</Dialog.Header>
			<div class="grid gap-2">
				<Label for="label">Name</Label>
				<Input id="label" bind:value={label} autofocus />
			</div>
			<Dialog.Footer>
				<Button variant="outline" type="button" onclick={() => (app.renaming = null)}>Cancel</Button>
				<Button type="submit" disabled={!label.trim()}>Save</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root open={app.removing !== null} onOpenChange={(o) => !o && (app.removing = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Remove {app.removing?.label}?</AlertDialog.Title>
			<AlertDialog.Description>
				Switcher deletes its saved session for {app.removing?.riotId}. The Riot account itself isn't touched, and you can
				add it again by signing in.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="outline" onclick={() => (app.removing = null)}>Cancel</Button>
			<Button
				variant="destructive"
				onclick={async () => {
					if (app.removing) await app.remove(app.removing);
					app.removing = null;
				}}
			>
				Remove
			</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<Dialog.Root open={app.settingsOpen} onOpenChange={(o) => (app.settingsOpen = o)}>
	<Dialog.Content class="sm:max-w-[500px]">
		<Dialog.Header>
			<Dialog.Title>Settings</Dialog.Title>
		</Dialog.Header>
		<label class="flex cursor-pointer items-center gap-4 rounded-lg border px-4 py-3">
			<span class="flex-1">
				<span class="block text-sm font-medium">Keep Switcher open after launch</span>
				<span class="text-muted-foreground block text-xs">Otherwise it minimizes once the game starts.</span>
			</span>
			<Switch checked={app.snap?.settings.keepOpen ?? false} onCheckedChange={(v) => app.setKeepOpen(v)} />
		</label>
		<div class="flex items-center gap-4 rounded-lg border px-4 py-3">
			<div class="grid size-8 shrink-0 place-items-center rounded-lg {updater.update ? 'bg-red-500/15' : 'bg-success/12'}">
				{#if updater.update}
					<ArrowDownToLineIcon class="text-primary size-4" />
				{:else}
					<CircleCheckIcon class="text-success size-4" />
				{/if}
			</div>
			<div class="min-w-0 flex-1">
				<div class="flex items-center gap-2">
					<p class="text-sm font-medium">Switcher {updater.version}</p>
					{#if updater.update}
						<Badge>{updater.update.version} available</Badge>
					{:else if updater.checkedAt}
						<Badge variant="secondary">Up to date</Badge>
					{/if}
				</div>
				<p class="text-muted-foreground truncate text-xs">
					{updater.checkedAt ? `Checked ${timeAgo(updater.checkedAt)}` : "Not checked yet"} · updates come from GitHub
				</p>
			</div>
			{#if updater.update}
				<Button onclick={() => (updater.open = true)}>View</Button>
			{:else}
				<Button variant="outline" disabled={updater.checking} onclick={() => updater.check()}>
					<RefreshCwIcon class={updater.checking ? "animate-spin" : ""} /> Check
				</Button>
			{/if}
		</div>
		<div class="rounded-lg border px-4 py-3">
			<p class="text-sm font-medium">Riot Client</p>
			<p class="text-muted-foreground font-mono text-[11px] break-all">{app.snap?.clientPath ?? "Not found"}</p>
		</div>
		<div class="flex items-center gap-4 rounded-lg border px-4 py-3">
			<div class="min-w-0 flex-1">
				<p class="text-sm font-medium">Saved sessions</p>
				<p class="text-muted-foreground font-mono text-[11px] break-all">{app.snap?.profilesDir}</p>
			</div>
			<Button variant="outline" onclick={() => api.openFolder()}><FolderOpenIcon /> Open</Button>
		</div>
		<div class="bg-accent flex gap-3 rounded-lg p-3">
			<ShieldCheckIcon class="text-success mt-0.5 size-4 shrink-0" />
			<p class="text-muted-foreground text-xs">
				Switcher never stores passwords, only the Riot Client's “Stay signed in” session. Those files work like a
				password though, so don't share the folder. Avoid the Riot Client's “Sign out” button: it cancels the saved
				session. Use <span class="text-foreground">Add account</span> instead.
			</p>
		</div>
	</Dialog.Content>
</Dialog.Root>
