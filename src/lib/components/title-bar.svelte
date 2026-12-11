<script lang="ts">
	import { getCurrentWindow } from "@tauri-apps/api/window";
	import ArrowLeftRightIcon from "@lucide/svelte/icons/arrow-left-right";
	import MinusIcon from "@lucide/svelte/icons/minus";
	import SquareIcon from "@lucide/svelte/icons/square";
	import XIcon from "@lucide/svelte/icons/x";

	const win = getCurrentWindow();
	const btn = "grid h-full w-[46px] place-items-center text-muted-foreground transition-colors outline-none focus-visible:bg-accent focus-visible:text-foreground";
</script>

<header data-tauri-drag-region class="bg-sidebar flex h-9 shrink-0 items-center justify-between border-b">
	<div class="pointer-events-none flex items-center gap-2 pl-3.5">
		<ArrowLeftRightIcon class="text-accent-text size-3.5" />
		<span class="text-muted-foreground text-[13px] font-medium">Riot Switcher</span>
	</div>
	<div class="flex h-full">
		<button class="{btn} hover:bg-accent hover:text-foreground" aria-label="Minimize" onclick={() => win.minimize()}>
			<MinusIcon class="size-3.5" />
		</button>
		<button class="{btn} hover:bg-accent hover:text-foreground" aria-label="Maximize" onclick={() => win.toggleMaximize()}>
			<SquareIcon class="size-[11px]" />
		</button>
		<button class="{btn} hover:bg-[#e81123] hover:text-white" aria-label="Close" onclick={() => win.close()}>
			<XIcon class="size-3.5" />
		</button>
	</div>
</header>
