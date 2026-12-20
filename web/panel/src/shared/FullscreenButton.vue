<script setup lang="ts">
import { TwButton } from '@tweak/ui';
import { onScopeDispose, ref } from 'vue';
import { useT } from '@/i18n/texts';
import { inShell } from './shell';

const t = useT();
const root = document.documentElement;
const supported = !inShell && document.fullscreenEnabled &&
    typeof root.requestFullscreen === 'function' && typeof document.exitFullscreen === 'function';
const active = ref(!!document.fullscreenElement);
function sync() {
    active.value = !!document.fullscreenElement;
}
if (supported) {
    document.addEventListener('fullscreenchange', sync);
    onScopeDispose(() => document.removeEventListener('fullscreenchange', sync));
}

async function toggle() {
    try {
        if (document.fullscreenElement) await document.exitFullscreen();
        else await root.requestFullscreen({ navigationUI: 'hide' });
    } catch {
        sync();
    }
}
</script>

<template>
    <TwButton v-if="supported" variant="ghost" square size="lg" class="min-h-11 min-w-11"
        :icon="active ? 'icon-[lucide--minimize]' : 'icon-[lucide--maximize]'"
        :aria-label="active ? t('panel-exit-fullscreen') : t('panel-enter-fullscreen')" @click="toggle" />
</template>
