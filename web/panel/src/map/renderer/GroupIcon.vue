<script setup lang="ts">
import { TwIcon } from '@tweak/ui';
import { computed, useTemplateRef, watchPostEffect } from 'vue';
import { useLegible } from './legible';
import { hex, ink, palette, tinted } from './markers';
import type { IconReader } from './symbols';

const props = defineProps<{ icon: number | null; color: number; read?: IconReader; badge?: boolean }>();
const legible = useLegible();
const canvas = useTemplateRef('canvas');
const emblem = computed(() => props.icon === null ? undefined : props.read?.(props.icon));
const color = computed(() => props.badge ? ink(hex(props.color), palette(getComputedStyle(document.documentElement))) : legible(props.color));
const side = Math.ceil(20 * devicePixelRatio);
watchPostEffect(() => {
    const el = canvas.value;
    if (!el || !emblem.value) return;
    const { image, glyph } = emblem.value;
    const context = el.getContext('2d')!;
    context.clearRect(0, 0, side, side);
    context.imageSmoothingQuality = 'high';
    const tint = color.value.startsWith('var(') ? getComputedStyle(el).color : color.value;
    context.drawImage(glyph ? tinted(image, side, tint) : image, 0, 0, side, side);
});
</script>

<template>
    <canvas v-if="emblem" ref="canvas" :width="side" :height="side" class="size-5 shrink-0" :style="{color}" />
    <TwIcon v-else name="icon-[lucide--map-pin]" class="size-5 shrink-0" :style="{color}" />
</template>
