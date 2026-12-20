import { mount } from '@vue/test-utils';
import { expect, it } from 'vitest';

import TextControl from './TextControl.vue';

const text = { kind: 'text', size: 4, bytes: false } as const;

it('keeps a typed text as a draft, also once sent', async () => {
    const control = mount(TextControl, { props: { name: 'Name', control: text, disabled: false } });
    await control.get('input').setValue('Abc');
    expect(control.emitted('update:draft')).toEqual([['Abc']]);
    const restored = mount(TextControl, {
        props: { name: 'Name', control: text, disabled: false, draft: 'Abc' },
    });
    expect(restored.get('input').element.value).toBe('Abc');
    expect(restored.get('input').attributes('maxlength')).toBe('4');
    await restored.get('button').trigger('click');
    expect(restored.emitted('write')).toEqual([['Abc']]);
    expect(restored.emitted('update:draft')).toBeUndefined();
});

it('sends nothing while disabled or empty', async () => {
    const off = mount(TextControl, {
        props: { name: 'Bytes', control: { ...text, bytes: true }, disabled: true, draft: '90' },
    });
    await off.get('input').trigger('keydown', { key: 'Enter' });
    expect(off.emitted('write')).toBeUndefined();
    expect(off.get('input').attributes('maxlength')).toBeUndefined();
    const empty = mount(TextControl, { props: { name: 'Name', control: text, disabled: false } });
    expect(empty.get('button').attributes('disabled')).toBeDefined();
});
