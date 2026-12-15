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
	import InterruptedBanner from "$lib/components/interrupted-banner.svelte";
	import CompatBanner from "$lib/components/compat-banner.svelte";

	import UpdateDialog from "$lib/components/update-dialog.svelte";
	import { updater } from "$lib/updater.svelte";

	onMount(() => {
		if (!import.meta.env.DEV) setTimeout(() => updater.init(), 1500);
		return app.init();
	});
</script>

{#snippet banners()}
	{#if app.snap?.interrupted || app.snap?.compatWarning}
		<div class="flex flex-col gap-2 px-8 pt-5">
			{#if app.snap.interrupted}<InterruptedBanner journal={app.snap.interrupted} />{/if}
			{#if app.snap.compatWarning}<CompatBanner reason={app.snap.compatWarning} />{/if}
		</div>
	{/if}
{/snippet}

<div class="flex h-screen flex-col">
	<TitleBar />
	{#if app.snap}
		{#if app.accounts.length === 0}
			{@render banners()}
			<EmptyState />
		{:else}
			<div class="flex min-h-0 flex-1">
				<AccountsSidebar />
				<div class="flex min-w-0 flex-1 flex-col">
					{@render banners()}
					{#if app.selected}
						<AccountView acc={app.selected} />
					{/if}
				</div>
			</div>
		{/if}
	{/if}
</div>

<AddAccountDialog />
<Prompts />
<ManageDialogs />
<UpdateDialog />
<Toaster position="bottom-right" richColors />
