<!-- The two questions a switch can stop on: an unsaved signed-in account, and a running game. -->
<script lang="ts">
	import { app } from "$lib/app.svelte";
	import * as AlertDialog from "$lib/components/ui/alert-dialog/index.js";
	import { Button } from "$lib/components/ui/button/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import SaveIcon from "@lucide/svelte/icons/save";

	const unsaved = $derived(app.unsavedPrompt);
	const isAdd = $derived(unsaved?.action.kind === "add");
	const cur = $derived(app.current);
	const game = $derived(app.gamePrompt);
</script>

<AlertDialog.Root open={unsaved !== null} onOpenChange={(o) => !o && (app.unsavedPrompt = null)}>
	<AlertDialog.Content class="sm:max-w-[480px]">
		<AlertDialog.Header>
			<AlertDialog.Title>Save {cur?.riotId ?? "this account"} first?</AlertDialog.Title>
			<AlertDialog.Description>
				You're signed in as {cur?.riotId}, which isn't in Switcher yet. {isAdd ? "Continuing" : "Switching"} replaces its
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
			<Button variant="outline" onclick={() => unsaved && app.perform(unsaved.action, { ...unsaved.opts, saveCurrent: false })}>
				{isAdd ? "Continue without saving" : "Switch without saving"}
			</Button>
			<Button onclick={() => unsaved && app.perform(unsaved.action, { ...unsaved.opts, saveCurrent: true })}>
				<SaveIcon />
				{isAdd ? "Save & continue" : "Save & switch"}
			</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root open={game !== null} onOpenChange={(o) => !o && (app.gamePrompt = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>{game?.game} is running</AlertDialog.Title>
			<AlertDialog.Description>
				{game?.action.kind === "add" ? "Adding an account" : "Switching"} closes it. If you're in a match, you'll leave
				it, which can count as a dodge or AFK.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<Button variant="outline" onclick={() => (app.gamePrompt = null)}>Keep playing</Button>
			<Button variant="destructive" onclick={() => game && app.perform(game.action, { ...game.opts, force: true })}>
				Close {game?.game} and continue
			</Button>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
