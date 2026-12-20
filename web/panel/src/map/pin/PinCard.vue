<script setup lang="ts">
import { TwButton, TwEmpty, TwSpinner } from '@tweak/ui';
import { computed, ref, shallowRef, watch } from 'vue';
import type { MapCard } from '@/api';
import { useT } from '@/i18n/texts';
import type { MapControls, ReadyMap } from '@/session/map';
import GroupIcon from '../renderer/GroupIcon.vue';
import { hex } from '../renderer/markers';
import type { Listing } from '../sidebar/listing';
import PinActions from './PinActions.vue';
import PinGallery from './PinGallery.vue';
import './pin-note.css';
import type { IconReader } from '../renderer/symbols';

const props = defineProps<{ data: ReadyMap; list: Listing; id: number; control: MapControls; read: IconReader }>();
const confirming = defineModel<boolean>('confirming', { required: true });
defineEmits<{ close: [] }>();
const pin = computed(() => props.data.scene.pins[props.id]!);
const t = useT();
const kind = computed(() => {
    const { group, mine } = pin.value;
    if (!group) return mine ? t('panel-map-mine') : t('panel-map-pack-pins');
    const category = props.data.scene.categories[group[0]]!;
    return `${category.name} / ${category.groups[group[1]]!.name}`;
});
const card = shallowRef<MapCard>();
const failed = ref(false);
const attempt = ref(0);
// A personal pin's own note can change under an open card; a pack's cannot.
const notes = computed(() => (pin.value.mine ? props.data.notes : 0));
const position = computed(() => card.value?.position?.flatMap((value, i) =>
    value === null ? [] : [{ axis: 'XYZ'[i], value: Math.round(value) }]));
watch([() => props.id, attempt, notes], async ([id], _, cleanup) => {
    const controller = new AbortController();
    cleanup(() => controller.abort());
    failed.value = false;
    try {
        const answer = await props.data.resources.pin(id, controller.signal);
        if (!controller.signal.aborted) card.value = answer;
    } catch {
        if (!controller.signal.aborted) failed.value = true;
    }
}, { immediate: true });
</script>

<template>
    <header class="flex shrink-0 items-start gap-u-2 px-u-3 py-u-3">
        <span class="grid size-10 shrink-0 place-items-center rounded-lg" :style="{ backgroundColor: hex(pin.color) }">
            <GroupIcon badge :icon="pin.icon" :color="pin.color" :read />
        </span>
        <div class="min-w-0 flex-1 [overflow-wrap:anywhere]">
            <h2 class="type-lead line-clamp-2 text-ellipsis text-fg-1">{{ pin.name }}</h2>
            <p class="type-meta line-clamp-2 text-fg-3">{{ kind }}<template v-if="pin.mine && pin.group"> · {{ t('panel-map-mine') }}</template><template v-if="pin.above !== null"> · {{ pin.above ? t('panel-map-above') : t('panel-map-below') }}</template></p>
        </div>
        <TwButton variant="ghost" size="lg" class="min-h-11 min-w-11" square icon="icon-[lucide--x]" :aria-label="t('panel-drawer-close')" @click="$emit('close')" />
    </header>
    <article class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-u-3 [overflow-wrap:anywhere]">
        <div v-if="card" class="flex flex-col gap-u-3 pb-u-3">
            <PinGallery v-if="card.pictures" :pin="id" :pictures="card.pictures" :resources="data.resources" />
            <p v-if="position?.length" class="type-code tw-panel flex flex-wrap gap-x-u-4 gap-y-u-1 rounded-md px-u-3 py-u-2 text-fg-1 tabular-nums select-text">
                <span v-for="{axis, value} in position" :key="axis" class="whitespace-nowrap"><span class="text-fg-3">{{ axis }}</span> {{ value }}</span>
            </p>
            <div v-if="card.description_html" class="pin-note type-body space-y-u-3 text-fg-2 select-text" v-html="card.description_html" />
        </div>
        <TwEmpty v-if="failed" :title="t('panel-map-card-failed')">
            <template #actions><TwButton tone="accent" :label="t('panel-map-retry')" @click="attempt++" /></template>
        </TwEmpty>
        <TwSpinner v-else-if="!card" />
    </article>
    <PinActions v-model:confirming="confirming" :control :id :name="pin.name" :card :found="list.found.value.has(id)" />
</template>
