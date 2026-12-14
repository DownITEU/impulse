import { mount } from '@vue/test-utils';
import { expect, it } from 'vitest';
import { nextTick } from 'vue';

import NumberControl from './NumberControl.vue';

const apply = { kind: 'number', min: 0, max: 100, step: 1, apply: true, once: false } as const;
const once = { kind: 'number', min: 0, max: 100000, step: 1, apply: false, once: true } as const;

it('takes its staged number away with it', async () => {
    const staged: boolean[] = [];
    const onStaged = (waiting: boolean) => staged.push(waiting);
    const number = mount(NumberControl, {
        props: { name: 'Gold', control: apply, value: 0, disabled: false, onStaged },
    });
    await number.find('input').trigger('keydown', { key: 'ArrowUp' });
    await nextTick();
    number.unmount();
    expect(staged).toEqual([true, false]);
});

it('sends a once number and empties the field at once', async () => {
    const sent: number[] = [];
    const number = mount(NumberControl, {
        props: {
            name: 'Ammo',
            control: once,
            value: 0,
            disabled: false,
            onSet: (v: number) => sent.push(v),
        },
    });
    const input = number.find('input');
    const send = number.findAll('button').find((button) => button.text() === 'Send')!;
    expect(send.attributes('disabled')).toBeDefined();
    await input.setValue('30');
    await input.trigger('change');
    await input.trigger('blur');
    await nextTick();
    expect(send.attributes('disabled')).toBeUndefined();
    await send.trigger('click');
    await nextTick();
    expect(sent).toEqual([30]);
    expect((input.element as HTMLInputElement).value).toBe('');
    expect(send.attributes('disabled')).toBeDefined();
});

it('sends a once fraction as typed, whatever the step', async () => {
    const sent: number[] = [];
    const number = mount(NumberControl, {
        props: {
            name: 'Ammo',
            control: once,
            value: 0,
            disabled: false,
            onSet: (v: number) => sent.push(v),
        },
    });
    const input = number.find('input');
    await input.setValue('1.25');
    await input.trigger('change');
    await input.trigger('blur');
    await nextTick();
    await number
        .findAll('button')
        .find((button) => button.text() === 'Send')!
        .trigger('click');
    expect(sent).toEqual([1.25]);
});

it('drops a once draft when the control goes off', async () => {
    const number = mount(NumberControl, {
        props: { name: 'Ammo', control: once, value: 0, disabled: false },
    });
    const input = number.find('input');
    await input.setValue('30');
    await input.trigger('change');
    await input.trigger('blur');
    await nextTick();
    expect((input.element as HTMLInputElement).value).not.toBe('');
    await number.setProps({ disabled: true });
    await nextTick();
    expect((input.element as HTMLInputElement).value).toBe('');
});
