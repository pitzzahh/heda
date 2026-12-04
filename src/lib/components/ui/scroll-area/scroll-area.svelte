<script lang="ts">
	import { ScrollArea as ScrollAreaPrimitive } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import { cn } from '#lib/utils/index.js';
	import { type ScrollAreaScrollbar, scrollArea } from './variants.js';

	let {
		children,
		maxHeight = '16rem',
		scrollbar = 'auto',
		class: classProp,
		viewportRef = $bindable(null),
		viewportProps,
		...rest
	}: ScrollAreaPrimitive.RootProps & {
		children: Snippet;
		maxHeight?: string;
		scrollbar?: ScrollAreaScrollbar;
		/** Exposes the actual scrollable element, for callers that need to drive its scroll
		 * position themselves (e.g. Conversation's auto-follow). */
		viewportRef?: HTMLDivElement | null;
		/** Escape hatch for props that must land on the real scrollable element, not the
		 * outer root (role, aria-*, tabindex, extra scroll/pointer listeners). */
		viewportProps?: Omit<ScrollAreaPrimitive.ViewportProps, 'children' | 'ref'>;
	} = $props();

	const styles = $derived(scrollArea({ scrollbar }));

	let atTop = $state(true);
	let atBottom = $state(true);

	// Fades tell the reader there is more; a styled scrollbar alone does not on touch.
	function measure() {
		if (!viewportRef) return;
		atTop = viewportRef.scrollTop <= 1;
		atBottom = viewportRef.scrollTop + viewportRef.clientHeight >= viewportRef.scrollHeight - 1;
	}

	// Effect: a ResizeObserver on the mounted viewport, an external DOM API.
	$effect(() => {
		if (!viewportRef) return;
		measure();
		const observer = new ResizeObserver(measure);
		observer.observe(viewportRef);
		return () => observer.disconnect();
	});
</script>

<ScrollAreaPrimitive.Root
	data-slot="scroll-area"
	data-scrollbar={scrollbar}
	class={cn(styles.root(), classProp)}
	{...rest}
>
	<ScrollAreaPrimitive.Viewport
		{...viewportProps}
		bind:ref={viewportRef}
		onscroll={(event) => {
			measure();
			viewportProps?.onscroll?.(event);
		}}
		data-slot="scroll-area-viewport"
		style="max-height: {maxHeight}"
		class={cn(styles.viewport(), viewportProps?.class)}
	>
		{@render children()}
	</ScrollAreaPrimitive.Viewport>
	{#if scrollbar === 'auto'}
		<ScrollAreaPrimitive.Scrollbar
			data-slot="scroll-area-scrollbar"
			orientation="vertical"
			class="flex touch-none p-0.5 transition-colors select-none data-[orientation=horizontal]:h-2.5 data-[orientation=horizontal]:flex-col data-[orientation=vertical]:w-2.5"
		>
			<ScrollAreaPrimitive.Thumb
				data-slot="scroll-area-thumb"
				class="relative flex-1 rounded-full bg-border-strong"
			/>
		</ScrollAreaPrimitive.Scrollbar>
		<ScrollAreaPrimitive.Corner />
	{/if}

	<span
		aria-hidden="true"
		style:opacity={atTop ? 0 : 1}
		class="pointer-events-none absolute inset-x-0 top-0 h-6 bg-linear-to-b from-background to-transparent transition-opacity duration-(--duration-fast)"
	></span>
	<span
		aria-hidden="true"
		style:opacity={atBottom ? 0 : 1}
		class="duration-(--duration-fast pointer-events-none absolute inset-x-0 bottom-0 h-6 bg-linear-to-t from-background to-transparent transition-opacity"
	></span>
</ScrollAreaPrimitive.Root>
