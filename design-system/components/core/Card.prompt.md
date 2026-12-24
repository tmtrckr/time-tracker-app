The surface every content block sits on (source: `Common/Card.tsx`).

```jsx
<Card padding="md">…</Card>
```

Padding 0/16/24/32px. Flat: 1px `--border-card`, 12px radius, no shadow, no hover. Settings, Dashboard, Reports, Marketplace and Transcripts all use it. A clickable card (History row) changes only its border to `--border-field` on hover, 150ms.
