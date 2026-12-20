<script setup lang="ts" generic="T extends { key: string } | number">
import { computed, type Directive, onBeforeUnmount, onBeforeUpdate, onMounted, onUpdated, ref, useTemplateRef, watch } from 'vue';

import { Heights } from './heights';

/** Measured rows in the existing page scroll. Only stateless content can reuse a slot. A number is its own key. */
const props = defineProps<{
    items: T[];
    estimate: number;
    canFocus: (item: T) => boolean;
    recycle?: boolean;
}>();

const list = useTemplateRef('list');
type Key = string | number;
const keyOf = (item: { key: string } | number): Key =>
    typeof item === 'number' ? item : item.key;

const focused = ref<Key>();
const start = ref(0);
const end = ref(4);
const revision = ref(0);
let host: HTMLElement | null = null;
let sizes = new Map<Key, number>();
const layout = computed(() => {
    const result = new Heights(props.items.length, props.estimate);
    const kept = new Map<Key, number>();
    const byKey = new Map<Key, number>();
    const { items } = props;
    for (let index = 0; index < items.length; index++) {
        const key = keyOf(items[index]!);
        byKey.set(key, index);
        const height = sizes.get(key);
        if (height) {
            kept.set(key, height);
            result.measure(index, height);
        }
    }
    sizes = kept;
    return { heights: result, byKey };
});
const heights = computed(() => layout.value.heights);

// A drawer can be moving while it opens. Screen coordinates include its transform.
function top(node: HTMLElement): number {
    let y = 0;
    for (let el: HTMLElement | null = node; el; el = el.offsetParent as HTMLElement | null) y += el.offsetTop;
    return y;
}

let bottom = 0;
function scrolled() {
    if (!host) return;
    bottom = host.scrollHeight - host.clientHeight - host.scrollTop < 1 ? host.scrollTop : 0;
    read();
}

// A jump to the last page can expose taller rows. Never undo a focus scroll in another column.
watch(revision, () => {
    if (host && bottom > 0 && host.scrollTop >= bottom && end.value === props.items.length) host.scrollTop = host.scrollHeight;
}, { flush: 'post' });

function read() {
    if (!host || !list.value) return;
    const y = host.scrollTop + top(host) + host.clientTop - top(list.value);
    start.value = Math.max(0, heights.value.at(y) - 3);
    end.value = Math.min(props.items.length, heights.value.at(y + host.clientHeight) + 4);
}

const observer = new ResizeObserver((entries) => {
    let changed = false;
    for (const entry of entries) {
        const index = Number((entry.target as HTMLElement).dataset.row);
        const item = props.items[index];
        const height = entry.borderBoxSize[0]?.blockSize;
        if (item !== undefined && height && heights.value.measure(index, height)) {
            sizes.set(keyOf(item), height);
            changed = true;
        }
    }
    if (changed) revision.value++;
    read();
});
const vMeasure: Directive<HTMLElement, Key> = {
    mounted: (el) => observer.observe(el, { box: 'border-box' }),
    updated(el, { value, oldValue }) {
        if (value !== oldValue) {
            observer.unobserve(el);
            observer.observe(el, { box: 'border-box' });
        }
    },
    unmounted: (el) => observer.unobserve(el),
};

watch(heights, read, { flush: 'post' });
onMounted(() => {
    for (let el: HTMLElement | null = list.value; el; el = el.parentElement) {
        observer.observe(el);
        if (/auto|scroll/.test(getComputedStyle(el).overflowY)) {
            host = el;
            break;
        }
        // A heading or notice above the list can move it without resizing it.
        for (let prev = el.previousElementSibling; prev; prev = prev.previousElementSibling) observer.observe(prev);
    }
    host?.addEventListener('scroll', scrolled, { passive: true });
    read();
});
onBeforeUnmount(() => {
    observer.disconnect();
    host?.removeEventListener('scroll', scrolled);
});

// Native Tab must find the next enabled control even across a gap of disabled rows.
const stops = computed(() => {
    const { items, canFocus } = props;
    const at = focused.value === undefined ? -1 : (layout.value.byKey.get(focused.value) ?? -1);
    const next = (from: number, step: number) => {
        for (let i = from; i >= 0 && i < items.length; i += step) if (canFocus(items[i]!)) return i;
        return -1;
    };
    const pinned = [next(0, 1), next(items.length - 1, -1)];
    if (at >= 0) pinned.push(at, next(at - 1, -1), next(at + 1, 1));
    return pinned.filter((i) => i >= 0);
});

// Moving a recycled DOM node can blur a control even when its record stays mounted.
let active: HTMLElement | null = null;
let activeKey: Key | undefined;
onBeforeUpdate(() => {
    activeKey = focused.value;
    const node = document.activeElement;
    active = activeKey !== undefined && node instanceof HTMLElement && list.value?.contains(node) ? node : null;
});
onUpdated(() => {
    if (active?.isConnected) {
        if (active.closest('li')?.dataset.key !== String(activeKey)) active.blur();
        else if (document.activeElement === document.body) active.focus({ preventScroll: true });
    }
    active = null;
});

let slots = new Map<Key, number>();
const visible = computed(() => {
    const { items } = props;
    const indices = new Set(stops.value);
    const small = items.length <= 16;
    const last = small ? items.length : Math.min(end.value, items.length);
    for (let i = small ? 0 : start.value; i < last; i++) indices.add(i);
    const ordered = [...indices].sort((a, b) => a - b);
    const next = new Map<Key, number>();
    if (props.recycle) {
        for (const i of ordered) {
            const key = keyOf(items[i]!);
            const slot = slots.get(key);
            if (slot !== undefined) next.set(key, slot);
        }
        // A slot crossing a focused sibling makes Vue move (and blur) that sibling.
        const used = new Set(focused.value === undefined ? next.values() : slots.values());
        let slot = 0;
        for (const i of ordered) {
            const key = keyOf(items[i]!);
            if (next.has(key)) continue;
            while (used.has(slot)) slot++;
            next.set(key, slot++);
        }
    }
    slots = next;
    void revision.value;
    let edge = 0;
    const rows = ordered.map((index) => {
        const item = items[index]!;
        const gap = heights.value.top(index) - heights.value.top(edge);
        edge = index + 1;
        const key = keyOf(item);
        return { item, key, index, gap, slot: next.get(key) ?? key };
    });
    return { rows, after: heights.value.top(items.length) - heights.value.top(edge) };
});
</script>

<template>
    <ul ref="list" class="flex flex-none flex-col" :style="{ paddingBottom: `${visible.after}px` }" @focusout="focused = undefined">
        <li
            v-for="{ item, key, index, gap, slot } in visible.rows"
            :key="slot"
            v-measure="key"
            :data-row="index"
            :data-key="key"
            :aria-posinset="index + 1"
            :aria-setsize="items.length"
            :style="{ marginTop: `${gap}px` }"
            @focusin="focused = key">
            <slot :item :index />
        </li>
    </ul>
</template>
