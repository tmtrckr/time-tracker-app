Centered dialog over a 50% black, blurred backdrop (source: `Common/Modal.tsx`).

```jsx
<Modal title="Delete This Session?" onClose={close}>…</Modal>
```

Max width 512 (idle prompt 448). Confirm dialogs: 14px body, buttons right-aligned with 12px gap, `secondary` Cancel then `danger` or `primary`. Add Entry uses two `flex:1` buttons.
