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
	import DownloadIcon from "@lucide/svelte/icons/download";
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
	<Dialog.Content class="sm:max-w-[480px]">
		<Dialog.Header>
			<Dialog.Title>Settings</Dialog.Title>
		</Dialog.Header>
		<label class="flex cursor-pointer items-center gap-4 rounded-lg px-4 py-3 ring-1 ring-border">
			<span class="flex-1">
				<span class="block text-sm font-medium">Keep Switcher open after launch</span>
				<span class="text-muted-foreground block text-xs">Otherwise it minimizes once the game starts.</span>
			</span>
			<Switch checked={app.snap?.settings.keepOpen ?? false} onCheckedChange={(v) => app.setKeepOpen(v)} />
		</label>
		<div class="grid gap-1">
			<p class="text-sm font-medium">Riot Client</p>
			<p class="text-muted-foreground font-mono text-xs break-all">{app.snap?.clientPath ?? "Not found"}</p>
		</div>
		<div class="grid gap-2">
			<p class="text-sm font-medium">Saved sessions</p>
			<p class="text-muted-foreground font-mono text-xs break-all">{app.snap?.profilesDir}</p>
			<Button variant="outline" class="w-fit" onclick={() => api.openFolder()}><FolderOpenIcon /> Open folder</Button>
		</div>
		<div class="flex items-center gap-4">
			<div class="flex-1">
				<p class="text-sm font-medium">Version {updater.version || "–"}</p>
				<p class="text-muted-foreground text-xs">
					{#if updater.progress !== null}
						Downloading update… {Math.round(updater.progress * 100)}%
					{:else if updater.update}
						Version {updater.update.version} is ready to install.
					{:else}
						Updates come from GitHub Releases.
					{/if}
				</p>
			</div>
			{#if updater.update}
				<Button disabled={updater.progress !== null} onclick={() => updater.install()}>
					<DownloadIcon /> Update
				</Button>
			{:else}
				<Button variant="outline" disabled={updater.checking} onclick={() => updater.check()}>
					<RefreshCwIcon class={updater.checking ? "animate-spin" : ""} /> Check for updates
				</Button>
			{/if}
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
