<!-- Rename, remove, restore conflicts and settings. -->
<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { api, type Trashed } from "$lib/api";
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
	import { timeAgo } from "$lib/format";
	import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
	import ClipboardCopyIcon from "@lucide/svelte/icons/clipboard-copy";
	import RotateCcwIcon from "@lucide/svelte/icons/rotate-ccw";
	import AccountAvatar from "./account-avatar.svelte";
	import { updater } from "$lib/updater.svelte";
	import { onMount } from "svelte";
	import { getVersion } from "@tauri-apps/api/app";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import ExternalLinkIcon from "@lucide/svelte/icons/external-link";

	onMount(async () => {
		if (!updater.version) updater.version = await getVersion();
	});

	let label = $state("");
	/** A Recently removed entry waiting for "Delete now" to be confirmed. */
	let purging = $state<Trashed | null>(null);
	$effect(() => {
		if (app.renaming) label = app.renaming.label;
	});

	const trash = $derived([...(app.snap?.trash ?? [])].sort((a, b) => b.removedAt - a.removedAt));
	const conflictWhen = $derived(app.restoreConflict ? timeAgo(app.restoreConflict.trashed.removedAt) : "");

	async function removeAccount(permanent: boolean) {
		const acc = app.removing;
		app.removing = null;
		if (acc) await app.remove(acc, permanent);
	}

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
				Its saved session for {app.removing?.riotId} is kept in Recently removed for 7 days, then deleted. The Riot
				account itself isn't touched.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="ghost" onclick={() => (app.removing = null)}>Cancel</Button>
			<Button variant="destructive" onclick={() => removeAccount(true)}>Delete permanently</Button>
			<Button onclick={() => removeAccount(false)}>Remove</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={purging !== null} onOpenChange={(o) => !o && (purging = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Delete {purging?.label} now?</AlertDialog.Title>
			<AlertDialog.Description>
				Its saved session is deleted for good. You'll have to sign in to {purging?.riotId} again to add it back.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="ghost" onclick={() => (purging = null)}>Cancel</Button>
			<Button
				variant="destructive"
				onclick={() => {
					const t = purging;
					purging = null;
					if (t) app.deleteTrashed(t);
				}}>Delete</Button
			>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={app.restoreConflict !== null} onOpenChange={(o) => !o && (app.restoreConflict = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Replace the current copy?</AlertDialog.Title>
			<AlertDialog.Description>
				{app.restoreConflict?.message}
				The saved copy moves to Recently removed and the one removed {conflictWhen} takes its place.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="ghost" onclick={() => (app.restoreConflict = null)}>Keep current</Button>
			<Button onclick={() => app.restoreConflict && app.restore(app.restoreConflict.trashed, true)}>Replace</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<Dialog.Root open={app.settingsOpen} onOpenChange={(o) => (app.settingsOpen = o)}>
	<Dialog.Content class="max-h-[calc(100%_-_2rem)] gap-4 overflow-y-auto sm:max-w-[520px]">
		<Dialog.Header>
			<Dialog.Title>Settings</Dialog.Title>
		</Dialog.Header>
		<div class="bg-background divide-y rounded-[10px] border border-input">
			<label class="flex cursor-pointer items-center gap-4 px-4 py-3.5">
				<span class="flex-1">
					<span class="block text-sm font-medium">Keep Switcher open after launch</span>
					<span class="text-muted-foreground block text-[13px]">Otherwise it minimizes once the game starts.</span>
				</span>
				<Switch checked={app.snap?.settings.keepOpen ?? false} onCheckedChange={(v) => app.setKeepOpen(v)} />
			</label>
			<div class="flex items-center gap-4 px-4 py-3.5">
				<div class="min-w-0 flex-1">
					<div class="flex items-center gap-2">
						<p class="text-sm font-medium">Switcher {updater.version}</p>
						{#if updater.update}
							<span class="flex items-center gap-1 text-xs font-medium">
								<ArrowDownToLineIcon class="size-3.5" />{updater.update.version} available
							</span>
						{:else if updater.checkedAt}
							<span class="text-success flex items-center gap-1 text-xs font-medium">
								<CircleCheckIcon class="size-3.5" />Up to date
							</span>
						{/if}
					</div>
					<p class="text-muted-foreground truncate text-[13px]">
						{updater.checkedAt ? `Checked ${timeAgo(updater.checkedAt)}` : "Not checked yet"} · updates come from GitHub
					</p>
				</div>
				{#if updater.update}
					<Button onclick={() => (updater.open = true)}>View</Button>
				{:else}
					<Button variant="outline" disabled={updater.checking} onclick={() => updater.check()}>
						<RefreshCwIcon class="text-muted-foreground {updater.checking ? 'animate-spin' : ''}" /> Check
					</Button>
				{/if}
			</div>
			<div class="flex items-center gap-4 px-4 py-3.5">
				<div class="min-w-0 flex-1">
					<p class="text-sm font-medium">Made by rynzuki</p>
					<p class="text-muted-foreground text-[13px]">Free and open source. Bugs and ideas go on GitHub.</p>
				</div>
				<Button variant="outline" onclick={() => openUrl("https://github.com/rynzuki/riot-switcher")}>
					<ExternalLinkIcon class="text-muted-foreground" /> GitHub
				</Button>
			</div>
			<div class="px-4 py-3.5">
				<p class="text-sm font-medium">Riot Client</p>
				<p class="text-muted-foreground font-mono text-xs break-all">{app.snap?.clientPath ?? "Not found"}</p>
			</div>
			<div class="flex items-center gap-4 px-4 py-3.5">
				<div class="min-w-0 flex-1">
					<p class="text-sm font-medium">Saved sessions</p>
					<p class="text-muted-foreground font-mono text-xs break-all">{app.snap?.profilesDir}</p>
				</div>
				<Button variant="outline" onclick={() => api.openFolder()}><FolderOpenIcon class="text-muted-foreground" /> Open</Button>
			</div>
			{#if trash.length > 0}
				<div class="px-4 py-3.5">
					<p class="text-sm font-medium">Recently removed</p>
					<p class="text-muted-foreground text-[13px]">Kept for 7 days after removal, then deleted.</p>
					<ul class="-mx-1.5 mt-2 flex max-h-[168px] flex-col gap-0.5 overflow-y-auto">
						{#each trash as t (t.id)}
							<li class="flex items-center gap-2.5 rounded-lg px-1.5 py-1.5">
								<AccountAvatar puuid={t.puuid} label={t.label} />
								<div class="min-w-0 flex-1">
									<p class="truncate text-sm font-medium">{t.label}</p>
									<p class="text-muted-foreground truncate text-xs">
										{#if t.riotId !== t.label}{t.riotId} · {/if}Removed {timeAgo(t.removedAt)}
									</p>
								</div>
								<Button variant="outline" size="sm" disabled={app.busy} onclick={() => app.restore(t)}>
									<RotateCcwIcon class="text-muted-foreground" /> Restore
								</Button>
								<Button variant="ghost" size="sm" class="text-muted-foreground" disabled={app.busy} onclick={() => (purging = t)}>
									Delete now
								</Button>
							</li>
						{/each}
					</ul>
				</div>
			{/if}
			<div class="flex items-center gap-4 px-4 py-3.5">
				<div class="min-w-0 flex-1">
					<p class="text-sm font-medium">Diagnostics</p>
					<p class="text-muted-foreground text-[13px]">
						A report for bug reports. Riot IDs, account IDs and your user folder are removed.
					</p>
				</div>
				<Button variant="outline" disabled={app.reporting} onclick={() => app.copyReport()}>
					<ClipboardCopyIcon class="text-muted-foreground" /> Copy report
				</Button>
			</div>
		</div>
		<div class="flex gap-2.5 px-1">
			<ShieldCheckIcon class="text-success mt-0.5 size-4 shrink-0" />
			<p class="text-muted-foreground text-[13px] leading-relaxed">
				Switcher never stores passwords, only the Riot Client's “Stay signed in” session. Those files work like a
				password though, so don't share the folder. Avoid the Riot Client's “Sign out” button: it cancels the saved
				session. Use <span class="text-foreground">Add account</span> instead.
			</p>
		</div>
	</Dialog.Content>
</Dialog.Root>
