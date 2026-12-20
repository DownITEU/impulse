<script setup lang="ts">
import { TwButton, TwDrawer, TwEmpty, TwSpinner } from '@tweak/ui';
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue';
import type { MapCommand } from '@/api';
import { useT } from '@/i18n/texts';
import type { MapControls, ReadyMap } from '@/session/map';
import FullscreenButton from '@/shared/FullscreenButton.vue';
import { useMedia } from '@/shared/wide';
import PinCard from './pin/PinCard.vue';
import type { Stack } from './renderer/pick';
import { usePlane } from './renderer/usePlane';
import Layers from './sidebar/Layers.vue';
import { listing } from './sidebar/listing';
import PinList from './sidebar/PinList.vue';
import Sidebar from './sidebar/Sidebar.vue';

const props = defineProps<{ data: ReadyMap; control: MapControls; send: (command: MapCommand) => void }>();
const detail = defineModel<boolean>('detail', { required: true });
const confirming = defineModel<boolean>('confirming', { required: true });
const { player } = props.control;
const emit = defineEmits<{ close: [] }>();
const t = useT();
const { scene } = props.data;
const list = listing(() => props.data, props.send);
const dock = useMedia('(min-width: 900px) and (min-height: 540px)');
const side = useMedia('(min-width: 640px) and (max-height: 539px), (min-width: 1200px)');
const host = useTemplateRef('host');
const set = computed(() => props.data.list.set);
const { view, status, missing, retry, icon, filesCame, following, tilted } = usePlane(host, set, { scene, images: props.data.resources, show }, list.stage);
watch(() => props.data.files, filesCame);
const browseWidth = 'min(380px, 94vw)';
const cardWidth = '360px';
const initial = 0.6;
const snaps = [initial, 0.91];
const snap = ref<number | null>(initial);
const tracking = computed(() => player.value?.target);
const placed = computed(() => !!player.value?.at);
const canFollow = computed(() => player.value?.tracks && player.value.run !== null);
watch(() => player.value?.run, () => { following.value = false; });
watch([player, view, status, following], ([live, controls, state, follow]) => {
    if (state === 'ready') controls?.position(live, follow);
});
type Overlay = 'browse' | 'layers' | { pin: number } | (Stack & { ids: number[] });
const overlay = shallowRef<Overlay>();
const panel = computed(() => !dock.value && overlay.value === 'browse');
const layers = computed(() => overlay.value === 'layers');
const sheet = computed(() => typeof overlay.value === 'object');
const pin = computed(() => typeof overlay.value === 'object' && 'pin' in overlay.value ? overlay.value : undefined);
const selected = computed(() => pin.value?.pin);
const highlight = computed(() => {
    const id = selected.value;
    return id !== undefined && list.visible.value.includes(id) ? id : undefined;
});
const stack = computed(() => typeof overlay.value === 'object' && 'ids' in overlay.value ? overlay.value : undefined);
const alert = computed(() => missing.value ? t('panel-map-missing') : '');

function display(next?: Overlay) {
    view.value?.cancel();
    confirming.value = false;
    props.control.dismiss();
    if (typeof next === 'object') following.value = false;
    overlay.value = next;
    detail.value = next !== undefined;
}
function dismiss() {
    display();
}
function show(ids: number[], group?: Stack) {
    if (!ids.length) return dismiss();
    if (!group) return choose(ids[0]!);
    snap.value = initial;
    display({ ...group, ids });
}
function choose(id: number) {
    snap.value = initial;
    display({ pin: id });
}
const card = useTemplateRef('card');
watch([card, highlight, view, status, side], ([element, id, controls, state, landscape], _, cleanup) => {
    if (!element || id === undefined || !controls || state !== 'ready') return;
    const observer = new ResizeObserver(() => {
        if (!host.value || controls !== view.value || id !== highlight.value) return;
        const height = Math.min(host.value.clientHeight - 80, element.offsetHeight + 15);
        controls.reveal(id, landscape ? 0 : Math.max(0, height), landscape ? element.offsetWidth : 0);
    });
    observer.observe(element);
    cleanup(() => observer.disconnect());
}, { flush: 'post' });
function page(offset: number) {
    if (stack.value) view.value?.page({ id: stack.value.id, count: stack.value.count, offset });
}
function close() {
    if (overlay.value !== undefined) dismiss();
    else emit('close');
}
watch(detail, on => { if (!on && overlay.value !== undefined) dismiss(); });
watch(dock, wide => { if (wide && overlay.value === 'browse') dismiss(); });
watch([list.visible, () => props.data.list.look.clusters, set, view], () => { if (stack.value) dismiss(); });
// A PC progress update alone must not take the open card away.
watch([() => props.data.list.query, list.filter, list.hidden, list.scope,
    () => props.data.list.pins, () => props.data.list.teleport_only, () => props.data.list.teleports], () => {
    if (selected.value !== undefined && !list.handles.value.includes(selected.value)) dismiss();
});
watch([highlight, status, view], ([id, state, controls]) => {
    if (state === 'ready') controls?.select(id);
});
</script>

<template>
    <aside v-if="dock" class="tw-panel safe-py flex flex-col" :style="{ width: browseWidth }" :inert="layers">
        <Sidebar :read="icon" :list :dock :selected @choose="choose">
            <template v-if="$slots.tabs" #title><slot name="tabs" /></template>
        </Sidebar>
    </aside>
    <div class="relative min-w-0 flex-1 overflow-hidden" :data-status="status" :inert="panel || layers">
        <div ref="host" class="size-full"></div>
        <div class="safe-p pointer-events-none absolute inset-0 flex flex-col">
            <div class="flex items-start justify-between gap-u-2 p-u-3" :style="{ marginRight: side && sheet ? cardWidth : undefined }">
                <div class="flex min-w-0 flex-col items-start gap-u-2">
                    <div class="tw-panel pointer-events-auto flex max-w-full items-center rounded-lg">
                        <TwButton variant="ghost" square size="lg" class="min-h-11 min-w-11" icon="icon-[lucide--arrow-left]" :aria-label="t('panel-drawer-close')" @click="close" />
                        <TwButton v-if="!dock" variant="ghost" size="lg" truncate class="min-h-11" icon="icon-[lucide--list]" :label="t('panel-map-browse')" @click="display('browse')" />
                        <TwButton variant="ghost" square size="lg" class="min-h-11 min-w-11" icon="icon-[lucide--layers]" :aria-label="t('panel-map-layers')" @click="display('layers')" />
                        <FullscreenButton />
                    </div>
                    <div v-if="tracking != null" class="tw-panel pointer-events-auto flex max-w-full items-center rounded-lg">
                        <TwButton variant="ghost" truncate icon="icon-[lucide--route]" class="min-h-11 min-w-0" :label="scene.pins[tracking]?.name" @click="choose(tracking)" />
                        <span v-if="player?.distance != null" class="type-meta shrink-0 pr-u-3 text-fg-2 tabular-nums">{{ Math.round(player.distance) }}</span>
                    </div>
                </div>
                <div v-if="status === 'ready'" class="tw-panel pointer-events-auto flex shrink-0 flex-col rounded-lg *:min-h-11 *:min-w-11">
                    <TwButton v-if="canFollow" :variant="following ? 'soft' : 'ghost'" :tone="following ? 'accent' : 'neutral'" size="lg" square icon="icon-[lucide--locate-fixed]" :pressed="following" :solid="false" :disabled="!placed && !following" :aria-label="!placed && !following ? t('panel-map-no-fix') : following ? t('panel-map-unfollow') : t('panel-map-follow')" @click="following = !following" />
                    <TwButton variant="ghost" size="lg" icon="icon-[lucide--plus]" square :aria-label="t('panel-map-zoom-in')" @click="view?.zoomIn()" />
                    <TwButton variant="ghost" size="lg" icon="icon-[lucide--minus]" square :aria-label="t('panel-map-zoom-out')" @click="view?.zoomOut()" />
                    <TwButton :variant="tilted ? 'soft' : 'ghost'" :tone="tilted ? 'accent' : 'neutral'" :pressed="tilted" :solid="false" size="lg" icon="icon-[lucide--box]" square :aria-label="t('panel-map-tilt')" @click="view?.tilt(following ? player?.at : undefined)" />
                    <TwButton variant="ghost" size="lg" icon="icon-[lucide--rotate-ccw]" square :aria-label="t('panel-map-fit')" @click="view?.reset()" />
                </div>
            </div>
            <div v-if="alert" class="tw-panel pointer-events-auto mx-u-3 flex max-w-full items-center gap-u-2 self-center rounded-lg px-u-3 py-u-1">
                <span class="type-hint text-fg-2">{{ alert }}</span>
                <TwButton variant="ghost" tone="accent" wrap :label="t('panel-map-retry')" @click="retry" />
            </div>
        </div>
        <TwEmpty v-if="status === 'failed'" :title="t('panel-map-failed')" class="absolute inset-x-0 top-1/3">
            <template #actions><TwButton tone="accent" :label="t('panel-map-retry')" @click="retry" /></template>
        </TwEmpty>
        <TwEmpty v-else-if="status === 'loading'" :title="t('panel-map-loading')" class="pointer-events-none absolute inset-0">
            <template #leading><TwSpinner /></template>
        </TwEmpty>
    </div>
    <TwDrawer v-if="!dock" side="left" modal="trap-focus" :open="panel" :title="scene.name" bare :style="{ width: browseWidth }" @update:open="!$event && panel && dismiss()">
        <Sidebar v-if="panel" :read="icon" :list :dock @close="dismiss" @choose="choose">
            <template v-if="$slots.tabs" #title><slot name="tabs" /></template>
        </Sidebar>
    </TwDrawer>
    <TwDrawer side="right" modal="trap-focus" :open="layers" :title="t('panel-map-layers')" @update:open="!$event && layers && dismiss()">
        <Layers v-if="layers" :list />
    </TwDrawer>
    <TwDrawer :open="sheet" :modal="false" :side="side ? 'right' : 'bottom'"
        :title="t('panel-map-browse')" bare v-model:snap-point="snap" :snap-points="snaps"
        :style="side ? { width: cardWidth } : dock ? { left: browseWidth } : undefined"
        @update:open="!$event && sheet && dismiss()">
        <div ref="card" class="flex min-h-0 flex-1 flex-col">
            <PinCard v-if="pin" :key="pin.pin" :id="pin.pin" :data :list :control :read="icon" v-model:confirming="confirming" @close="dismiss" />
            <template v-else-if="stack">
                <div class="flex shrink-0 items-center gap-u-2 px-u-3 py-u-1">
                    <span class="type-name min-w-0 flex-1 truncate text-fg-1">{{ t('panel-map-stack') }} · {{ stack.count }}</span>
                    <TwButton variant="ghost" size="lg" class="min-h-11 min-w-11" square icon="icon-[lucide--x]" :aria-label="t('panel-drawer-close')" @click="dismiss" />
                </div>
                <div :key="stack.offset" class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
                    <PinList :ids="stack.ids" :list :scene @choose="choose" />
                </div>
            </template>
            <div v-if="stack && view && stack.count > view.pageSize" class="flex shrink-0 justify-between p-u-2">
                <TwButton variant="outline" :disabled="!stack.offset" :label="t('panel-map-previous')" @click="page(stack.offset - view.pageSize)" />
                <TwButton variant="outline" :disabled="stack.offset + view.pageSize >= stack.count" :label="t('panel-map-next')" @click="page(stack.offset + view.pageSize)" />
            </div>
        </div>
    </TwDrawer>
</template>
