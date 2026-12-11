// Light enough to read as text on a 15% tint of themselves. No red (the accent) and no purple.
const HUES = ["#5fd3c4", "#8ea2ff", "#f5c46a", "#f08dc4", "#6cc5f0", "#a3d977", "#f29a6b", "#c9b6a0"];

/** Stable avatar colour per account. */
export function accountColor(puuid: string): string {
	let h = 0;
	for (const c of puuid) h = (h * 31 + c.charCodeAt(0)) >>> 0;
	return HUES[h % HUES.length];
}

export function initials(label: string): string {
	const words = label.replace(/#.*/, "").trim().split(/[\s_\-]+/).filter(Boolean);
	if (words.length >= 2) return (words[0][0] + words[1][0]).toUpperCase();
	return (words[0] ?? "?").slice(0, 2).toUpperCase();
}

export function timeAgo(ms: number): string {
	if (!ms) return "never";
	const s = Math.max(0, (Date.now() - ms) / 1000);
	if (s < 60) return "just now";
	const units: [number, string][] = [
		[60, "min"],
		[3600, "hour"],
		[86400, "day"],
		[604800, "week"],
		[2629800, "month"],
	];
	let [div, name] = units[0];
	for (const u of units) if (s >= u[0]) [div, name] = u;
	const n = Math.floor(s / div);
	return `${n} ${name}${n === 1 ? "" : "s"} ago`;
}

export function errorText(e: unknown): string {
	return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
