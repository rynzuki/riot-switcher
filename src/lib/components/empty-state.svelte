<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { Button } from "$lib/components/ui/button/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import UsersIcon from "@lucide/svelte/icons/users";
	import PlusIcon from "@lucide/svelte/icons/plus";
	import UserPlusIcon from "@lucide/svelte/icons/user-plus";

	let saving = $state(false);
	async function save() {
		saving = true;
		await app.saveCurrent();
		saving = false;
	}
</script>

<div class="flex flex-1 flex-col items-center justify-center gap-7 p-8">
	<div class="bg-secondary grid size-18 place-items-center rounded-[20px] ring-1 ring-border">
		<UsersIcon class="text-primary size-8" />
	</div>
	<div class="grid max-w-110 gap-2 text-center">
		<h1 class="text-2xl font-semibold tracking-tight">Switch Riot accounts in one click</h1>
		<p class="text-muted-foreground text-sm leading-relaxed">
			Switcher keeps the “Stay signed in” session of each account on this PC and swaps them for you. Your passwords are
			never stored.
		</p>
	</div>
	{#if app.current}
		<div class="bg-card flex w-110 items-center gap-3 rounded-xl px-4 py-3.5 ring-1 ring-border">
			<AccountAvatar puuid={app.current.puuid} label={app.current.riotId} class="size-9 text-[13px]" />
			<div class="min-w-0 flex-1">
				<p class="truncate text-sm font-semibold">{app.current.riotId}</p>
				<p class="text-muted-foreground text-xs">Signed in to the Riot Client right now</p>
			</div>
			<Button disabled={saving} onclick={save}><PlusIcon /> Save</Button>
		</div>
	{/if}
	<Button variant="outline" onclick={() => app.perform({ kind: "add", reauth: null })}>
		<UserPlusIcon />
		{app.current ? "Add another account" : "Add an account"}
	</Button>
</div>
