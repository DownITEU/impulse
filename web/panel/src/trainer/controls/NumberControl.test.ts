import { mount } from '@vue/test-utils';
import { expect, it } from 'vitest';
import { nextTick } from 'vue';

import NumberControl from './NumberControl.vue';

const apply = {
    kind: 'number',
    min: 0,
    max: 100,
    step: 1,
    apply: true,
    add: false,
    once: false,
} as const;
const add = { ...apply, add: true } as const;
const once = {
    kind: 'number',
    min: 0,
    max: 100000,
    step: 1,
    apply: false,
    add: false,
    once: true,
} as const;

it('restores a staged number after scrolling without sending it', async () => {
    const props = { name: 'Gold', control: apply, value: 0, disabled: false };
    const number = mount(NumberControl, { props });
    await number.find('input').trigger('keydown', { key: 'ArrowUp' });
    await nextTick();
    expect(number.emitted('set')).toBeUndefined();
    expect(number.emitted('update:draft')).toEqual([[1]]);
    number.unmount();
    const restored = mount(NumberControl, { props: { ...props, draft: 1 } });
    expect(restored.get('input').element.value).toBe('1');
    await restored
        .findAll('button')
        .find((button) => button.text() === 'Apply')!
        .trigger('click');
    expect(restored.emitted('set')).toEqual([[1]]);
    restored.unmount();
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

it('repeats an Add with the staged amount and keeps it', async () => {
    const number = mount(NumberControl, {
        props: { name: 'Gold', control: add, value: 0, disabled: false, draft: 100 },
    });
    expect(number.findAll('button').some((button) => button.text() === 'Apply')).toBe(false);
    const press = number.findAll('button').find((button) => button.text() === 'Add')!;
    await press.trigger('click');
    await press.trigger('click');
    expect(number.emitted('set')).toEqual([[100], [100]]);
    expect(number.emitted('update:draft')).toBeUndefined();
});

it('does not send a number the game already shows', async () => {
    const number = mount(NumberControl, {
        props: { name: 'Weight', control: { ...apply, apply: false }, value: 3, disabled: false },
    });
    await number.find('input').setValue('3');
    await number.find('input').trigger('change');
    expect(number.emitted('set')).toBeUndefined();
});
