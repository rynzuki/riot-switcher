<script lang="ts" module>
	import { app } from "$lib/app.svelte";
	import { updater } from "$lib/updater.svelte";

	/**
	 * True while something else owns the keyboard: a run, an open dialog or prompt.
	 * Window-level shortcuts stay off then, so they never act behind a dialog.
	 */
	export function keysInert(target: EventTarget | null) {
		if (app.busy) return true;
		if (
			app.adding ||
			app.renaming ||
			app.removing ||
			app.restoreConflict ||
			app.settingsOpen ||
			app.unsavedPrompt ||
			app.gamePrompt ||
			app.clientPrompt ||
			updater.open
		)
			return true;
		// A dialog that is closing (or one this list doesn't know about yet) still owns its keys.
		return target instanceof Element && target.closest("[role=dialog], [role=alertdialog]") !== null;
	}
</script>

<script lang="ts">
	import { tick } from "svelte";
	import { Button } from "$lib/components/ui/button/index.js";
	import { Input } from "$lib/components/ui/input/index.js";
	import AccountAvatar from "./account-avatar.svelte";
	import UserPlusIcon from "@lucide/svelte/icons/user-plus";
	import SettingsIcon from "@lucide/svelte/icons/settings";
	import SearchIcon from "@lucide/svelte/icons/search";
	import XIcon from "@lucide/svelte/icons/x";
	import ArrowDownToLineIcon from "@lucide/svelte/icons/arrow-down-to-line";

	let filterEl = $state<HTMLInputElement | null>(null);
	let nav = $state<HTMLElement | null>(null);
	/** Ctrl is held on its own: the rows show their Ctrl+1..9 digits. */
	let ctrlHeld = $state(false);
	const filtering = $derived(app.filter.trim() !== "");
	const hints = $derived(ctrlHeld && !keysInert(null));

	/** Something that takes typed text itself, so letters and arrows belong to it. */
	function editable(t: EventTarget | null) {
		return t instanceof HTMLElement && (t.isContentEditable || t.closest("input, textarea, select") !== null);
	}

	/** Selects the nth visible account, keeps it in view, and moves focus with it if a row had focus. */
	function selectAt(i: number) {
		const acc = app.visibleAccounts[i];
		if (!acc) return;
		app.select(acc.puuid);
		const row = nav?.querySelector<HTMLElement>(`[data-puuid="${CSS.escape(acc.puuid)}"]`);
		row?.scrollIntoView({ block: "nearest" });
		if (document.activeElement?.closest("[data-account-row]")) row?.focus();
	}

	function move(delta: number) {
		const list = app.visibleAccounts;
		if (list.length === 0) return;
		const i = list.findIndex((a) => a.puuid === app.selectedId);
		selectAt(i < 0 ? (delta > 0 ? 0 : list.length - 1) : Math.min(Math.max(i + delta, 0), list.length - 1));
	}

	/** Keeps a visible account selected while filtering, so Enter plays what's on screen. */
	function filtered() {
		const list = app.visibleAccounts;
		if (list.length > 0 && !list.some((a) => a.puuid === app.selectedId)) selectAt(0);
	}

	async function focusFilter() {
		await tick();
		filterEl?.focus();
		const end = app.filter.length;
		filterEl?.setSelectionRange(end, end);
	}

	function clearFilter() {
		app.filter = "";
		filterEl?.focus();
	}

	function onkeydown(e: KeyboardEvent) {
		if (e.key === "Control") {
			ctrlHeld = !e.altKey && !e.shiftKey && !e.metaKey;
			return;
		}
		if (e.defaultPrevented || e.isComposing || keysInert(e.target)) return;
		const inFilter = e.target === filterEl;
		// AltGr arrives as Ctrl+Alt on Windows but types a character.
		const altGr = e.getModifierState("AltGraph");

		if (e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey && !altGr) {
			const digit = /^(?:Digit|Numpad)([1-9])$/.exec(e.code);
			if (digit) {
				e.preventDefault();
				selectAt(Number(digit[1]) - 1);
			}
			return;
		}
		if (!altGr && (e.ctrlKey || e.altKey || e.metaKey)) return;

		if ((e.key === "ArrowDown" || e.key === "ArrowUp") && !e.shiftKey) {
			if (!inFilter && editable(e.target)) return;
			e.preventDefault();
			move(e.key === "ArrowDown" ? 1 : -1);
		} else if (e.key === "Escape") {
			if (app.filter) {
				e.preventDefault();
				app.filter = "";
			} else if (inFilter) {
				filterEl?.blur();
			}
		} else if (!inFilter && !editable(e.target)) {
			// Typing anywhere else starts a filter; "/" only jumps to it.
			if (e.key === "/") {
				e.preventDefault();
				focusFilter();
			} else if (e.key.length === 1 && e.key !== " ") {
				e.preventDefault();
				app.filter += e.key;
				filtered();
				focusFilter();
			}
		}
	}

	function onkeyup(e: KeyboardEvent) {
		if (e.key === "Control") ctrlHeld = false;
	}
</script>

<svelte:window {onkeydown} {onkeyup} onblur={() => (ctrlHeld = false)} />

<aside class="bg-sidebar text-sidebar-foreground flex w-68 shrink-0 flex-col border-r px-3 pt-4 pb-3">
	<div class="flex flex-col gap-2 pb-3 transition-opacity {app.busy ? 'opacity-60' : ''}">
		<div class="flex items-center justify-between px-2.5">
			<h2 class="text-[13px] font-semibold">Accounts</h2>
			<span class="text-muted-foreground text-xs">
				{filtering ? `${app.visibleAccounts.length} of ${app.accounts.length}` : `${app.accounts.length} saved`}
			</span>
		</div>
		<!-- Same columns as the account rows: the icon is centred over the avatars, the text starts where names do. -->
		<div class="relative">
			<span class="pointer-events-none absolute inset-y-0 left-2.5 grid w-[30px] place-items-center">
				<SearchIcon class="text-faint-foreground size-4" />
			</span>
			<Input
				bind:ref={filterEl}
				bind:value={app.filter}
				class="peer border-border h-10 rounded-lg pr-10 pl-[50px] text-sm shadow-none"
				placeholder="Filter accounts"
				aria-label="Filter accounts"
				spellcheck="false"
				autocomplete="off"
				disabled={app.busy}
				data-enter-plays
				oninput={(e) => {
					// Don't rely on bind:value having run first.
					app.filter = e.currentTarget.value;
					filtered();
				}}
			/>
			{#if app.filter}
				<Button
					variant="ghost"
					size="icon-xs"
					class="text-muted-foreground absolute top-1/2 right-2 -translate-y-1/2"
					title="Clear filter (Esc)"
					aria-label="Clear filter"
					disabled={app.busy}
					onclick={clearFilter}
				>
					<XIcon />
				</Button>
			{:else}
				<kbd
					class="text-faint-foreground bg-accent pointer-events-none absolute top-1/2 right-2.5 grid h-5 min-w-5
						-translate-y-1/2 place-items-center rounded px-1 font-sans text-xs peer-focus:hidden"
					title="Press / to filter">/</kbd
				>
			{/if}
		</div>
	</div>

	<nav
		bind:this={nav}
		class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto transition-opacity {app.busy ? 'opacity-60' : ''}"
	>
		{#each app.visibleAccounts as acc, i (acc.puuid)}
			{@const active = acc.puuid === app.selectedId}
			{@const signedIn = acc.puuid === app.current?.puuid}
			<!-- Enter on the focused selected row plays it; on another row it just selects. -->
			<button
				class="flex h-12 w-full shrink-0 items-center gap-2.5 rounded-lg px-2.5 text-left transition-colors outline-none
					focus-visible:ring-ring focus-visible:ring-2 focus-visible:ring-inset
					{active ? 'bg-sidebar-accent' : 'hover:bg-sidebar-accent/60'}"
				aria-current={active ? "true" : undefined}
				aria-keyshortcuts={i < 9 ? `Control+${i + 1}` : undefined}
				data-account-row
				data-puuid={acc.puuid}
				data-enter-plays={active ? "" : undefined}
				disabled={app.busy}
				onclick={() => app.select(acc.puuid)}
			>
				<AccountAvatar puuid={acc.puuid} label={acc.label} />
				<span class="min-w-0 flex-1">
					<span class="block truncate text-sm font-medium">{acc.label}</span>
					{#if acc.riotId !== acc.label}<span class="text-muted-foreground block truncate text-xs">{acc.riotId}</span>{/if}
				</span>
				{#if hints && i < 9}
					<kbd
						class="text-muted-foreground bg-background border-input grid h-5 min-w-5 shrink-0 place-items-center rounded
							border px-1 font-sans text-xs font-medium"
					>
						{i + 1}
					</kbd>
				{:else if acc.expired}
					<span class="text-muted-foreground flex shrink-0 items-center gap-1.5 text-xs">
						<span class="bg-warning size-[7px] rounded-full"></span>Expired
					</span>
				{:else if signedIn}
					<span class="text-muted-foreground flex shrink-0 items-center gap-1.5 text-xs">
						<span class="bg-success size-[7px] rounded-full"></span>Signed in
					</span>
				{/if}
			</button>
		{:else}
			<p class="text-muted-foreground px-2.5 py-3 text-[13px] leading-relaxed">
				No saved account matches "{app.filter.trim()}".
				<button
					class="hover:text-foreground rounded-sm font-medium underline underline-offset-3 outline-none
						focus-visible:ring-ring focus-visible:ring-2"
					onclick={clearFilter}>Clear filter</button
				>
			</p>
		{/each}
	</nav>

	{#if updater.update && !updater.progress}
		<div class="bg-card mb-2 flex items-center gap-2.5 rounded-[10px] border border-input p-3">
			<div class="bg-accent grid size-[30px] shrink-0 place-items-center rounded-lg">
				<ArrowDownToLineIcon class="size-4" />
			</div>
			<div class="min-w-0">
				<p class="text-[13px] leading-tight font-semibold">Update available</p>
				<p class="text-muted-foreground text-xs">Version {updater.update.version}</p>
				<button
					class="text-muted-foreground hover:text-foreground mt-0.5 rounded-sm text-[13px] font-medium underline underline-offset-3
						outline-none focus-visible:ring-ring focus-visible:ring-2"
					onclick={() => (updater.open = true)}
				>
					See what's new
				</button>
			</div>
		</div>
	{/if}

	<div class="flex flex-col gap-0.5 border-t pt-2 transition-opacity {app.busy ? 'opacity-60' : ''}">
		<!-- Same inset as the account rows: each icon sits centred in an avatar-wide slot, so labels line up with names. -->
		<Button
			variant="ghost"
			class="h-10 w-full justify-start gap-2.5 px-2.5"
			disabled={app.busy}
			onclick={() => app.perform({ kind: "add", reauth: null })}
		>
			<span class="grid w-[30px] shrink-0 place-items-center"><UserPlusIcon class="text-muted-foreground" /></span>
			<span>Add account</span>
		</Button>
		<Button variant="ghost" class="h-10 w-full justify-start gap-2.5 px-2.5" onclick={() => (app.settingsOpen = true)}>
			<span class="grid w-[30px] shrink-0 place-items-center"><SettingsIcon class="text-muted-foreground" /></span>
			<span>Settings</span>
		</Button>
	</div>
</aside>
