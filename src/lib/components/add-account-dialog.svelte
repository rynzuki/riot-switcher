<script lang="ts">
	import { untrack } from "svelte";
	import { toast } from "svelte-sonner";
	import { app } from "$lib/app.svelte";
	import { api } from "$lib/api";
	import * as Dialog from "$lib/components/ui/dialog/index.js";
	import { Button } from "$lib/components/ui/button/index.js";
	import { Input } from "$lib/components/ui/input/index.js";
	import { Label } from "$lib/components/ui/label/index.js";
	import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
	import RotateCcwIcon from "@lucide/svelte/icons/rotate-ccw";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";

	let nickname = $state("");
	let phase = $state<"waiting" | "saving" | "not-remembered">("waiting");
	const reauth = $derived(app.adding?.reauth ?? null);

	// Reset whenever the dialog opens.
	$effect(() => {
		if (app.adding) {
			untrack(() => {
				nickname = app.adding?.reauth?.label ?? "";
				phase = "waiting";
			});
		}
	});

	// Poll faster while waiting for the sign-in.
	$effect(() => {
		if (!app.adding) return;
		const t = setInterval(() => app.refresh(), 1500);
		return () => clearInterval(t);
	});

	// The session was cleared before the client opened, so any signed-in
	// account that shows up now is the one the user just signed in with.
	$effect(() => {
		const cur = app.current;
		if (!app.adding || !cur || untrack(() => phase) === "saving") return;
		if (!cur.remembered) {
			phase = "not-remembered";
			return;
		}
		phase = "saving";
		untrack(() => app.saveCurrent(nickname.trim() || null)).then((acc) => {
			if (acc) {
				toast.success(reauth ? `${acc.label} is signed in again` : `Saved ${acc.label}`, {
					description: `${acc.riotId} is ready to switch to.`,
				});
				app.adding = null;
			} else {
				phase = "waiting";
			}
		});
	});

	const steps = $derived([
		{ title: "Sign in to the Riot Client", desc: reauth ? `Use ${reauth.riotId}.` : "Use the account you want to add." },
		{ title: "Tick “Stay signed in”", desc: "Without it there is no session to save." },
		{
			title: phase === "saving" ? "Saving…" : "Waiting for sign-in…",
			desc: "Switcher saves the account as soon as the client signs in.",
		},
	]);
</script>

<Dialog.Root open={app.adding !== null} onOpenChange={(o) => !o && (app.adding = null)}>
	<Dialog.Content class="gap-5 sm:max-w-[460px]" interactOutsideBehavior="ignore">
		<Dialog.Header>
			<Dialog.Title>{reauth ? `Sign in to ${reauth.label} again` : "Add a Riot account"}</Dialog.Title>
			<Dialog.Description>
				The Riot Client opens at its sign-in screen. Sign in there and Switcher saves the account on its own.
			</Dialog.Description>
		</Dialog.Header>

		{#if phase === "not-remembered"}
			<div class="border-warning/35 bg-warning/8 flex gap-3 rounded-lg border p-3">
				<TriangleAlertIcon class="text-warning mt-0.5 size-4 shrink-0" />
				<p class="text-[13px]">
					<span class="font-semibold">“Stay signed in” wasn't ticked.</span>
					<span class="text-muted-foreground">
						Sign out in the Riot Client and sign in again with it ticked, otherwise there's nothing to save.
					</span>
				</p>
			</div>
		{/if}

		<div class="bg-background divide-y overflow-hidden rounded-[10px] border border-input">
			{#each steps as s, i (i)}
				{@const active = i === 2}
				<div class="flex items-center gap-3 px-3.5 py-3 {active ? 'bg-accent' : ''}">
					<span
						class="grid size-6 shrink-0 place-items-center rounded-full text-xs font-semibold
							{active ? '' : 'bg-secondary'}"
					>
						{#if active}<LoaderCircleIcon class="size-4.5 animate-spin" />{:else}{i + 1}{/if}
					</span>
					<div>
						<p class="text-sm {active ? 'font-semibold' : 'font-medium'}">{s.title}</p>
						<p class="text-muted-foreground text-[13px]">{s.desc}</p>
					</div>
				</div>
			{/each}
		</div>

		<div class="grid gap-2">
			<Label for="nickname">Nickname (optional)</Label>
			<Input id="nickname" placeholder="e.g. Smurf, Duo account" bind:value={nickname} />
		</div>

		<Dialog.Footer>
			<Button variant="ghost" onclick={() => api.openRiotClient()}><RotateCcwIcon class="text-muted-foreground" /> Reopen Riot Client</Button>
			<Button variant="outline" onclick={() => (app.adding = null)}>Cancel</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
