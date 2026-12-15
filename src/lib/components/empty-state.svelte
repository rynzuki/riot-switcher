<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { Button } from "$lib/components/ui/button/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import PlusIcon from "@lucide/svelte/icons/plus";
	import UserPlusIcon from "@lucide/svelte/icons/user-plus";
	import SettingsIcon from "@lucide/svelte/icons/settings";

	let saving = $state(false);
	async function save() {
		saving = true;
		await app.saveCurrent();
		saving = false;
	}
</script>

<div class="flex flex-1 items-center justify-center p-8">
	<div class="flex w-130 flex-col gap-6">
		<div class="grid gap-2.5">
			<h1 class="text-[26px] leading-tight font-semibold">Switch Riot accounts in one click</h1>
			<p class="text-muted-foreground text-[15px] leading-relaxed text-pretty">
				Switcher keeps the “Stay signed in” session of each account on this PC and swaps them for you. Your passwords are
				never stored.
			</p>
		</div>
		{#if app.current}
			<div class="grid gap-2.5">
				<h2 class="text-[13px] font-semibold">Found in the Riot Client</h2>
				<div class="bg-card flex items-center gap-3 rounded-[10px] border border-input py-3.5 pr-3.5 pl-4">
					<AccountAvatar puuid={app.current.puuid} label={app.current.riotId} class="size-9 text-[13px]" />
					<div class="min-w-0 flex-1">
						<p class="truncate text-[15px] font-semibold">{app.current.riotId}</p>
						<p class="text-muted-foreground flex items-center gap-1.5 text-[13px]">
							<span class="bg-success size-[7px] rounded-full"></span>Signed in to the Riot Client right now
						</p>
					</div>
					<Button disabled={saving} onclick={save}><PlusIcon /> Save</Button>
				</div>
			</div>
		{/if}
		<div class="flex items-center gap-3">
			<Button variant="outline" onclick={() => app.perform({ kind: "add", reauth: null })}>
				<UserPlusIcon class="text-muted-foreground" />
				{app.current ? "Add another account" : "Add an account"}
			</Button>
			<span class="text-muted-foreground text-[13px]">Signs you in through the Riot Client.</span>
		</div>
		<!-- The sidebar's Settings button isn't shown here; keep Recently removed reachable. -->
		<div class="flex items-center gap-3">
			<Button variant="ghost" size="sm" onclick={() => (app.settingsOpen = true)}>
				<SettingsIcon class="text-muted-foreground" /> Settings
			</Button>
			{#if app.snap?.trash.length}
				<span class="text-muted-foreground text-[13px]">
					Removed an account by mistake? Restore it from Recently removed.
				</span>
			{/if}
		</div>
	</div>
</div>
