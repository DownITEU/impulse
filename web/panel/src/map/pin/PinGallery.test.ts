import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, expect, it, vi } from 'vitest';
import type { MapResources } from '@/session/map';
import PinGallery from './PinGallery.vue';

afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
});

it('pages only pictures, drops a skipped read and releases each shown image', async () => {
    const create = vi.fn(() => 'blob:preview');
    const revoke = vi.fn();
    vi.stubGlobal('URL', { createObjectURL: create, revokeObjectURL: revoke });
    let finish!: (value: Blob) => void;
    const picture = vi
        .fn<MapResources['picture']>()
        .mockReturnValueOnce(
            new Promise<Blob>((resolve) => {
                finish = resolve;
            }),
        )
        .mockResolvedValue(new Blob());
    const resources = { picture } as unknown as MapResources;
    const wrapper = mount(PinGallery, { props: { pin: 4, pictures: 3, resources } });
    try {
        expect(picture).toHaveBeenCalledTimes(1);
        expect(picture.mock.calls[0]?.slice(0, 2)).toEqual([4, 0]);
        expect(wrapper.text()).toContain('1 / 3');
        const next = () => wrapper.findAll('button').at(-1)!.trigger('click');
        await next();
        expect(picture.mock.calls[0]?.[2].aborted).toBe(true);
        finish(new Blob());
        await flushPromises();
        expect(create).toHaveBeenCalledOnce();
        expect(picture.mock.calls[1]?.slice(0, 2)).toEqual([4, 1]);
        expect(wrapper.text()).toContain('2 / 3');
        expect(wrapper.find('video').exists()).toBe(false);
        expect(wrapper.get('img').attributes('src')).toBe('blob:preview');
        expect(wrapper.get('img').element.closest('button')).toBeNull();
        await next();
        await next();
        expect(wrapper.findAll('button').at(-1)!.attributes('disabled')).toBeDefined();
        expect(picture).toHaveBeenCalledTimes(3);
    } finally {
        wrapper.unmount();
    }
    expect(revoke).toHaveBeenCalledWith('blob:preview');
});

it('shows no pager for one picture', () => {
    const picture = vi.fn<MapResources['picture']>().mockResolvedValue(new Blob());
    const wrapper = mount(PinGallery, {
        props: { pin: 0, pictures: 1, resources: { picture } as unknown as MapResources },
    });
    expect(wrapper.findAll('button')).toHaveLength(0);
    wrapper.unmount();
});
