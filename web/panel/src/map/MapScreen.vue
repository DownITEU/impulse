<script setup lang="ts">
import { TwButton, TwEmpty, TwSpinner } from '@tweak/ui';
import { computed, shallowRef, watch } from 'vue';
import { useT } from '@/i18n/texts';
import { openMap } from '@/session/map';
import { useSession } from '@/session/store';
import FullscreenButton from '@/shared/FullscreenButton.vue';
import MapTabs from './MapTabs.vue';

const props = defineProps<{ game: number; active: boolean }>();
const emit = defineEmits<{ close: []; gone: [] }>();
const detail = defineModel<boolean>('detail', { required: true });
const confirming = defineModel<boolean>('confirming', { required: true });
const t = useT();
const { view, retry, command, choose, control } = openMap(props.game, () => props.active);
const session = useSession();
const tabs = computed(() => (session.maps && session.maps.maps.length > 1 ? session.maps : null));
const board = shallowRef<typeof import('./Board.vue').default>();
const failed = shallowRef(false);
async function load() {
    failed.value = false;
    try {
        board.value = (await import('./Board.vue')).default;
    } catch {
        failed.value = true;
    }
}
void load();
watch(view, (state) => {
    if (state.status === 'closed') emit('gone');
    if (state.status !== 'ready') {
        confirming.value = false;
        detail.value = false;
    }
}, { immediate: true, flush: 'sync' });
</script>

<template>
    <section class="fixed inset-0 flex bg-page text-fg-1">
        <component v-if="board && view.status === 'ready'" :is="board" :key="view.id" v-model:detail="detail" v-model:confirming="confirming" :data="view" :control :send="command" @close="emit('close')">
            <template v-if="tabs" #tabs><MapTabs :tabs @choose="choose" /></template>
        </component>
        <template v-else>
            <div class="absolute inset-x-u-3 top-u-3 safe-pt flex items-center gap-u-2">
                <div class="tw-panel flex rounded-lg">
                    <TwButton variant="ghost" square size="lg" class="min-h-11 min-w-11" icon="icon-[lucide--arrow-left]" :aria-label="t('panel-drawer-close')" @click="emit('close')" />
                    <FullscreenButton />
                </div>
                <!-- A map that fails to load can still be left for another. -->
                <MapTabs v-if="tabs && view.status === 'failed'" :tabs @choose="choose" />
            </div>
            <TwEmpty v-if="failed || view.status === 'failed'" class="m-auto" :title="t('panel-map-failed')" :description="view.status === 'failed' ? view.why : undefined">
                <template v-if="view.status !== 'failed' || view.why === undefined" #actions>
                    <TwButton tone="accent" :label="t('panel-map-retry')" @click="failed ? load() : retry()" />
                </template>
            </TwEmpty>
            <TwEmpty v-else class="m-auto" :title="view.status === 'idle' ? t('panel-link-connecting') : t('panel-map-loading')">
                <template #leading><TwSpinner /></template>
            </TwEmpty>
        </template>
    </section>
</template>
