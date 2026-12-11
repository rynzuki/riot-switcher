<script lang="ts">
	import { onMount } from "svelte";
	import { app } from "$lib/app.svelte";
	import { Toaster } from "$lib/components/ui/sonner/index.js";
	import TitleBar from "$lib/components/title-bar.svelte";
	import AccountsSidebar from "$lib/components/accounts-sidebar.svelte";
	import AccountView from "$lib/components/account-view.svelte";
	import EmptyState from "$lib/components/empty-state.svelte";
	import AddAccountDialog from "$lib/components/add-account-dialog.svelte";
	import Prompts from "$lib/components/prompts.svelte";
	import ManageDialogs from "$lib/components/manage-dialogs.svelte";

	import UpdateDialog from "$lib/components/update-dialog.svelte";
	import { updater } from "$lib/updater.svelte";

	onMount(() => {
		if (!import.meta.env.DEV) setTimeout(() => updater.init(), 1500);
		return app.init();
	});
</script>

<div class="flex h-screen flex-col">
	<TitleBar />
	{#if app.snap}
		{#if app.accounts.length === 0}
			<EmptyState />
		{:else}
			<div class="flex min-h-0 flex-1">
				<AccountsSidebar />
				{#if app.selected}
					<AccountView acc={app.selected} />
				{/if}
			</div>
		{/if}
	{/if}
</div>

<AddAccountDialog />
<Prompts />
<ManageDialogs />
<UpdateDialog />
<Toaster position="bottom-right" richColors />
