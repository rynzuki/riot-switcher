<!-- The questions a switch or an add can stop on: an unsaved signed-in account, a running game, and (adding only) an open Riot Client. -->
<script lang="ts">
	import { app } from "$lib/app.svelte";
	import { listNames } from "$lib/games";
	import * as AlertDialog from "$lib/components/ui/alert-dialog/index.js";
	import { Button } from "$lib/components/ui/button/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import SaveIcon from "@lucide/svelte/icons/save";

	const unsaved = $derived(app.unsavedPrompt);
	const isAdd = $derived(unsaved?.action.kind === "add");
	/** Adding with the client open: this prompt says so, which counts as agreeing to close it. */
	const unsavedClosesClient = $derived(isAdd && (app.snap?.clientOpen ?? false));
	const cur = $derived(app.current);
	const game = $derived(app.gamePrompt);
	const gameNames = $derived(listNames(game?.games ?? []));
	const several = $derived((game?.games.length ?? 0) > 1);
	const client = $derived(app.clientPrompt);
	const clientReauth = $derived(client?.action.kind === "add" ? client.action.reauth : null);
	/** The signed-in account, when it's saved and so survives the add. */
	const savedCur = $derived(app.currentAccount);
</script>

<AlertDialog.Root open={unsaved !== null} onOpenChange={(o) => !o && (app.unsavedPrompt = null)}>
	<AlertDialog.Content class="sm:max-w-[480px]">
		<AlertDialog.Header>
			<AlertDialog.Title>Save {cur?.riotId ?? "this account"} first?</AlertDialog.Title>
			<AlertDialog.Description>
				You're signed in as {cur?.riotId}, which isn't in Switcher yet. {isAdd
					? unsavedClosesClient
						? "Continuing closes the Riot Client and replaces its"
						: "Continuing replaces its"
					: "Switching replaces its"}
				session, so you'd have to type its password again to get back.
			</AlertDialog.Description>
		</AlertDialog.Header>
		{#if cur}
			<div class="bg-background flex items-center gap-3 rounded-[10px] border border-input px-3.5 py-3">
				<AccountAvatar puuid={cur.puuid} label={cur.riotId} />
				<div class="flex-1">
					<p class="text-sm font-semibold">{cur.riotId}</p>
					<p class="text-muted-foreground text-[13px]">Signed in now · not saved</p>
				</div>
				<span class="bg-secondary rounded px-2 py-0.5 text-xs font-medium">New</span>
			</div>
		{/if}
		<AlertDialog.Footer>
			<Button variant="ghost" onclick={() => (app.unsavedPrompt = null)}>Cancel</Button>
			<Button
				variant="outline"
				onclick={() =>
					unsaved &&
					app.perform(unsaved.action, { ...unsaved.opts, saveCurrent: false, closeClient: unsavedClosesClient })}
			>
				{isAdd ? "Continue without saving" : "Switch without saving"}
			</Button>
			<Button
				onclick={() =>
					unsaved &&
					app.perform(unsaved.action, { ...unsaved.opts, saveCurrent: true, closeClient: unsavedClosesClient })}
			>
				<SaveIcon />
				{isAdd ? "Save & continue" : "Save & switch"}
			</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={game !== null} onOpenChange={(o) => !o && (app.gamePrompt = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>{gameNames} {several ? "are" : "is"} running</AlertDialog.Title>
			<AlertDialog.Description>
				{game?.action.kind === "add"
					? `Adding an account closes ${several ? "them" : "it"} and the Riot Client.`
					: `Switching closes ${several ? "them" : "it"}.`} If you're in a match, you'll leave it, which can count as a dodge or AFK.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="outline" onclick={() => (app.gamePrompt = null)}>Keep playing</Button>
			<Button variant="destructive" onclick={() => game && app.perform(game.action, { ...game.opts, force: true })}>
				Close {several ? "them" : gameNames} and continue
			</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={client !== null} onOpenChange={(o) => !o && (app.clientPrompt = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Close the Riot Client?</AlertDialog.Title>
			<AlertDialog.Description>
				{clientReauth
					? `Signing in to ${clientReauth.label} again closes the Riot Client and reopens it at an empty sign-in screen.`
					: "Adding an account closes the Riot Client and reopens it at an empty sign-in screen for the new account."}
				{#if savedCur && savedCur.puuid !== clientReauth?.puuid}
					{savedCur.label} stays saved in Switcher and you can switch back to it any time.
				{/if}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="outline" onclick={() => (app.clientPrompt = null)}>Cancel</Button>
			<Button onclick={() => client && app.perform(client.action, { ...client.opts, closeClient: true })}>
				Close Riot Client and continue
			</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
