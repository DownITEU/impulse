import { computed } from 'vue';
import { useSession } from '@/session/store';
import { brightness, hex } from './markers';

/** A group's color on the panels, or a muted tone where it would vanish, as the desktop's `legible`. */
export function useLegible() {
    const session = useSession();
    const dark = computed(
        () => session.theme?.vars.find(([name]) => name === '--color-scheme')?.[1] !== 'light',
    );
    const muted = computed(() => session.theme?.vars.find(([name]) => name === '--text-3')?.[1]);
    return (rgb: number) => {
        const shade = brightness(hex(rgb));
        return (dark.value && shade < 60) || (!dark.value && shade > 200)
            ? (muted.value ?? 'var(--text-3)')
            : hex(rgb);
    };
}
